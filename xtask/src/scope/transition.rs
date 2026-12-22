//! `e2e:m0-admission-transition`: moving the active milestone from M0 to M1, with and without the
//! owner's exit record (BD-064, BD-065).
//!
//! `seed` builds in a sandbox what an agent could write on its own: both new M1 crates, the M1 row
//! active and M0's retired, one M1 verb active, both registries with fresh digests, and a complete
//! evidence bundle. The structural check accepts that tree; the real runner must refuse it. Every
//! other case hands [`admission::check`] a record from the sandbox, which the runner never reads.
//! No case builds or runs an M1 binary, and nothing here writes an owner's record.

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::registry::{Milestone, canonical_digest, parse_toml};

use super::{
    ParsedAllowlist, admission, check_allowlist_full, compute_scope_repo_digest, copy_scope_tree,
    execute_check_allowlist_subcommand, failure_receipt, parse_allowlist_file, render_receipt,
};
use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step};
use crate::evidence;

const ALLOWLIST: &str = "registries/allowlist.toml";
const VERBS: &str = "registries/verbs.toml";
/// Decision, owner, lead and date of the sandbox's own record.
const RATIFIED: [&str; 4] = [
    "ratified",
    "isolated-test-owner",
    "isolated-test-lead",
    "2026-12-01",
];
const USAGE: &str = "Usage: xtask admission-fixture <seed|live|structure|unratified|authorized|prepared-only|missing-owner|stale-row|altered-bundle|incomplete-gates|skipped-predecessor|two-active-rows|verb-ceiling|open-sev0|agent-file|history>\n";

fn read(root: &Path, rel: &str) -> Result<String, String> {
    fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

fn write(root: &Path, rel: &str, text: &str) -> Result<(), String> {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().ok_or("a file needs a directory")?)
        .and_then(|()| fs::write(&path, text))
        .map_err(|e| format!("{rel}: {e}"))
}

fn swap(text: &str, from: &str, to: &str) -> Result<String, String> {
    if text.contains(from) {
        Ok(text.replacen(from, to, 1))
    } else {
        Err(format!("nothing to replace: {from:?}"))
    }
}

/// Give a registry the digest of its present content, as any editor of it can.
fn repin(text: &str) -> Result<String, String> {
    let doc = parse_toml(text).map_err(|e| e.to_string())?;
    let old = doc
        .get_path(&["meta", "digest"])
        .and_then(|digest| digest.as_str())
        .ok_or("no [meta].digest")?;
    swap(text, old, &canonical_digest(&doc).to_hex())
}

/// The M1 workspace of plan §30.9: its two new crates, and M1's row active in place of M0's.
pub(super) fn advance_to_m1(root: &Path) -> Result<(), String> {
    let mut members = "    \"crates/fdcare-cli\",\n".to_owned();
    let mut rows = String::new();
    for (name, layer, owner) in [
        ("fdcare-acct", "K", "§25"),
        ("fdcare-bridge", "E", "§29, §33"),
    ] {
        write(
            root,
            &format!("crates/{name}/Cargo.toml"),
            &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        )?;
        write(root, &format!("crates/{name}/src/lib.rs"), "")?;
        members += &format!("    \"crates/{name}\",\n");
        rows += &format!(
            "\n[[crate]]\nid = \"crate-{name}\"\nname = \"{name}\"\nclosure = \"main\"\npath = \"crates/{name}\"\nlayer = \"{layer}\"\ncreated = \"M1\"\nstatus = \"active\"\nowner = \"{owner}\"\nmodules = []\n"
        );
    }
    let cargo = swap(
        &read(root, "Cargo.toml")?,
        "    \"crates/fdcare-cli\",\n",
        &members,
    )?;
    write(root, "Cargo.toml", &cargo)?;
    let mut allow = read(root, ALLOWLIST)?;
    for (from, to) in [
        ("active_milestone = \"M0\"", "active_milestone = \"M1\""),
        ("status = \"active\"", "status = \"tombstoned\""),
        ("status = \"proposed\"", "status = \"active\""),
    ] {
        allow = swap(&allow, from, to)?;
    }
    write(root, ALLOWLIST, &repin(&(allow + &rows))?)
}

/// Put the first M1 verb of the registry in service.
fn admit_first_m1_verb(root: &Path) -> Result<(), String> {
    let verbs = read(root, VERBS)?;
    let at = verbs
        .find("milestone = \"M1\"")
        .ok_or("the registry drafts no M1 verb")?;
    let (before, row) = verbs.split_at(at);
    let row = swap(row, "status = \"proposed\"", "status = \"active\"")?;
    write(root, VERBS, &repin(&(before.to_owned() + &row))?)
}

fn example_bundle(name: &str) -> Result<String, String> {
    evidence::golden_vectors()
        .into_iter()
        .find(|vector| vector.0 == name)
        .map(|vector| vector.3)
        .ok_or_else(|| format!("no example bundle {name}"))
}

/// A sandbox's registries, bundle and record, to be changed one at a time.
struct Case {
    allowlist: String,
    bundle: String,
    record: String,
}

impl Case {
    fn new(tree: &Path) -> Result<Self, String> {
        Ok(Self {
            allowlist: read(tree, ALLOWLIST)?,
            bundle: read(tree, &admission::bundle_path(Milestone::M0))?,
            record: read(tree, "owner/M0.toml")?,
        })
    }

    /// The record that fits this case as it stands.
    fn decide(&mut self, dir: &Path, decision: [&str; 4]) -> Result<(), String> {
        let parsed = self.store(dir)?;
        self.record = admission::record(dir, &parsed, Milestone::M0, decision)?;
        Ok(())
    }

    fn store(&self, dir: &Path) -> Result<ParsedAllowlist, String> {
        write(dir, ALLOWLIST, &self.allowlist)?;
        write(dir, &admission::bundle_path(Milestone::M0), &self.bundle)?;
        write(dir, "owner/M0.toml", &self.record)?;
        parse_allowlist_file(dir).map_err(|failures| {
            failures
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        })
    }
}

fn sandbox_record(dir: &Path, milestone: Milestone) -> Result<Vec<u8>, String> {
    fs::read(dir.join(format!("owner/{}.toml", milestone.as_str())))
        .map_err(|_| "the sandbox holds none".to_owned())
}

fn answer(phase: &str, dir: &Path, actor: &str, fields: Vec<(&str, JsonValue)>) -> String {
    let row = |milestone: Milestone| {
        parse_allowlist_file(dir)
            .ok()
            .and_then(|parsed| {
                let row = parsed
                    .milestones
                    .iter()
                    .find(|row| row.milestone == milestone)?;
                Some(admission::row_identity(row).to_hex())
            })
            .map_or(JsonValue::Null, JsonValue::str)
    };
    let mut all = vec![
        ("ok", JsonValue::Bool(true)),
        ("phase", JsonValue::str(phase)),
        ("actor", JsonValue::str(actor)),
        ("candidate", JsonValue::str(compute_scope_repo_digest(dir))),
        ("m0_row", row(Milestone::M0)),
        ("m1_row", row(Milestone::M1)),
    ];
    all.extend(fields);
    let body: Vec<String> = all
        .iter()
        .map(|(name, value)| format!("\"{name}\":{}", value.to_canonical_json()))
        .collect();
    format!("{{{}}}\n", body.join(","))
}

fn run(phase: &str, sandbox: &Path, repo_root: &Path) -> Result<(i32, String, String), String> {
    let base = sandbox.join("admission");
    let tree = base.join("tree");
    let ok = |text: String| Ok((0, text, String::new()));
    let count = |n: usize| JsonValue::Int(n as i128);
    let refusals = |failures: Vec<crate::workspace::CheckFailure>, dir: &Path| {
        Ok(render_receipt(failure_receipt(
            "GATE-SCOPE-01",
            format!("cargo run -p xtask -- admission-fixture {phase}"),
            dir,
            failures,
        )))
    };
    match phase {
        "seed" => {
            copy_scope_tree(repo_root, &tree)?;
            advance_to_m1(&tree)?;
            admit_first_m1_verb(&tree)?;
            write(
                &tree,
                &admission::bundle_path(Milestone::M0),
                &example_bundle("minimal")?,
            )?;
            write(&tree, "owner/M0.toml", "")?;
            let mut case = Case::new(&tree)?;
            case.decide(&tree, RATIFIED)?;
            case.store(&tree)?;
            return ok(answer(phase, &tree, "agent", vec![]));
        }
        "live" => {
            // The real tree: M0 needs no record, and its M1 row is a draft without one.
            let parsed = parse_allowlist_file(repo_root).map_err(|f| format!("{f:?}"))?;
            let now = admission::check(repo_root, &parsed, &admission::owner_record)
                .map_err(|f| format!("{f:?}"))?;
            let drafts = parsed
                .milestones
                .iter()
                .filter(|row| row.milestone > now.effective)
                .count();
            let bundle = read(repo_root, &admission::bundle_path(now.effective))?;
            let ready = evidence::exit_ready(&bundle, now.effective.as_str()).is_ok();
            let (prepared, _, _) = admission::prepare(repo_root);
            return ok(answer(
                phase,
                repo_root,
                "agent",
                vec![
                    ("effective", JsonValue::str(now.effective.as_str())),
                    ("owner_exits", count(now.exits.len())),
                    ("drafts", count(drafts)),
                    (
                        "m1_approved",
                        JsonValue::Bool(admission::owner_record(Milestone::M0).is_ok()),
                    ),
                    // A record is prepared for the owner only once no criterion is open.
                    (
                        "prepared_while_open",
                        JsonValue::Bool(prepared == 0 && !ready),
                    ),
                ],
            ));
        }
        "structure" => {
            let report = check_allowlist_full(&tree).map_err(|f| format!("{f:?}"))?;
            return ok(answer(
                phase,
                &tree,
                "agent",
                vec![
                    (
                        "active_milestone",
                        JsonValue::str(report.active_milestone.as_str()),
                    ),
                    ("main_crates", count(report.main_crates.len())),
                ],
            ));
        }
        // The shipped runner on the coherent rewrite, sandbox record and all.
        "unratified" => return Ok(execute_check_allowlist_subcommand(&[], &tree)),
        "agent-file" => {
            // The very bytes that authorize the sandbox, at a path this process could write.
            let read = admission::owner_file(&tree.join("owner/M0.toml"));
            return ok(answer(
                phase,
                &tree,
                "agent",
                vec![("accepted", JsonValue::Bool(read.is_ok()))],
            ));
        }
        _ => {}
    }

    let dir = base.join(phase);
    let mut case = Case::new(&tree)?;
    let edit = |text: &mut String, from: &str, to: &str| -> Result<(), String> {
        *text = swap(text, from, to)?;
        Ok(())
    };
    match phase {
        "authorized" | "history" => {}
        "prepared-only" => {
            case.decide(&dir, ["prepared", RATIFIED[1], RATIFIED[2], RATIFIED[3]])?
        }
        "missing-owner" => case.decide(&dir, [RATIFIED[0], "", RATIFIED[2], RATIFIED[3]])?,
        "stale-row" => edit(
            &mut case.allowlist,
            "    \"fdcare-bridge\",\n]",
            "    \"fdcare-bridge\",\n    \"fdcare-demand\",\n]",
        )?,
        "altered-bundle" => {
            // Another complete bundle: intact, but not the one the owner saw.
            edit(&mut case.bundle, "environment = \"", "environment = \"0")?;
            let line = case
                .bundle
                .lines()
                .find(|line| line.starts_with("environment = "))
                .ok_or("no environment digest")?
                .to_owned();
            edit(
                &mut case.bundle,
                &line,
                &format!("{}\"", &line[..line.len() - 2]),
            )?;
            case.bundle = repin(&case.bundle)?;
            evidence::exit_ready(&case.bundle, "M0")?;
        }
        "incomplete-gates" => {
            case.bundle = example_bundle("typical")?;
            case.decide(&dir, RATIFIED)?;
        }
        "skipped-predecessor" => {
            edit(
                &mut case.allowlist,
                "active_milestone = \"M1\"",
                "active_milestone = \"M2\"",
            )?;
            edit(
                &mut case.allowlist,
                "status = \"active\"",
                "status = \"tombstoned\"",
            )?;
            append_row(&mut case.allowlist)?;
            edit(&mut case.record, "admits = \"M1\"", "admits = \"M2\"")?;
        }
        "two-active-rows" => edit(
            &mut case.allowlist,
            "status = \"tombstoned\"",
            "status = \"active\"",
        )?,
        "verb-ceiling" => {
            edit(
                &mut case.allowlist,
                "verb_ceiling = \"M1\"",
                "verb_ceiling = \"M0\"",
            )?;
            case.decide(&dir, RATIFIED)?;
        }
        "open-sev0" => edit(
            &mut case.record,
            "open_sev0 = []",
            "open_sev0 = [\"synthetic-stop\"]",
        )?,
        _ => {
            return Ok((
                2,
                String::new(),
                format!("FDCARE-REF-346: unknown phase '{phase}'\n{USAGE}"),
            ));
        }
    }
    let mut parsed = case.store(&dir)?;
    if phase == "history" {
        // M0 judged by its own candidate: the row that was active, with no record asked for.
        parsed.active_milestone = Milestone::M0;
        for row in &mut parsed.milestones {
            row.status = if row.milestone == Milestone::M0 {
                fdcare_core::registry::RowStatus::Active
            } else {
                fdcare_core::registry::RowStatus::Proposed
            };
        }
    }
    match admission::check(&dir, &parsed, &|milestone| sandbox_record(&dir, milestone)) {
        Ok(admitted) => ok(answer(
            phase,
            &dir,
            "isolated test owner",
            vec![
                ("effective", JsonValue::str(admitted.effective.as_str())),
                ("owner_exits", count(admitted.exits.len())),
            ],
        )),
        Err(failures) => refusals(failures, &dir),
    }
}

/// An active M2 row with the content of M1's.
fn append_row(allowlist: &mut String) -> Result<(), String> {
    let at = allowlist
        .find("[[milestone]]\nid = \"allow-M1\"")
        .ok_or("no M1 row")?;
    let end = allowlist[at + 1..]
        .find("\n#")
        .map_or(allowlist.len(), |n| at + 1 + n);
    let row = allowlist[at..end].replace("M1", "M2").replacen(
        "status = \"tombstoned\"",
        "status = \"active\"",
        1,
    );
    allowlist.insert_str(end, &format!("\n{row}"));
    Ok(())
}

/// Phase entry point used by the shared harness.
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
) -> (i32, String, String) {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    world_dir
        .canonicalize()
        .map_err(|e| e.to_string())
        .and_then(|root| run(phase, &root, repo_root))
        .unwrap_or_else(|e| (5, String::new(), format!("admission fixture failed: {e}\n")))
}

/// CLI entry point for `xtask admission-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/admission-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (
            5,
            String::new(),
            format!("admission fixture sandbox: {e}\n"),
        );
    }
    execute_in_sandbox(args, &world_dir, repo_root)
}

/// `e2e:m0-admission-transition`.
#[must_use]
pub fn e2e_script() -> Script {
    let paths = |expect: Expect, fields: &[(&str, JsonValue)]| {
        fields
            .iter()
            .try_fold(expect, |expect, (path, value)| {
                expect.with_json_path(path, value.clone())
            })
            .expect("admission expectation")
    };
    let argv = |line: &str| {
        line.split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let phase = |name: &str, expect: Expect| {
        Step::new(
            name,
            argv(&format!("xtask admission-fixture {name}")),
            expect,
        )
    };
    let s = |value: &str| JsonValue::str(value);
    let n = |value: i128| JsonValue::Int(value);
    let refused = |exit: i32, code: u16| {
        Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code))
    };
    // One finding, and the one the case is about.
    let only = |name: &str, detail: &str| {
        phase(
            name,
            paths(
                refused(8, 524),
                &[
                    ("/ok", JsonValue::Bool(false)),
                    ("/counts/findings", n(1)),
                    ("/findings/0/detail", s(detail)),
                ],
            ),
        )
    };
    let by_record = |name: &str, why: &str| {
        only(
            name,
            &format!("M1 is not in force: exit record of M0: {why}"),
        )
    };
    Script {
        name: "m0-admission-transition".to_owned(),
        description: "A drafted M1 row, both registries rewritten together and a complete evidence bundle admit nothing without the owner's exit record: 524. In an isolated tree a ratified record admits M1, and stops doing so when a row, the bundle or the record changes. The live tree stays at M0".to_owned(),
        world_id: "sim-admission-transition-001".to_owned(),
        seed: 64,
        steps: vec![
            Step::new(
                "live-gate",
                argv("xtask check-allowlist --json"),
                paths(
                    Expect::ok(),
                    &[("/ok", JsonValue::Bool(true)), ("/counts/owner_exits", n(0))],
                ),
            ),
            phase(
                "live",
                paths(
                    Expect::ok(),
                    &[
                        ("/effective", s("M0")),
                        ("/owner_exits", n(0)),
                        ("/drafts", n(1)),
                        ("/m1_approved", JsonValue::Bool(false)),
                        ("/prepared_while_open", JsonValue::Bool(false)),
                    ],
                ),
            ),
            Step::new(
                "live-scope",
                argv("fdcare scope status --json"),
                paths(Expect::ok(), &[("/data/scope/active_milestone", s("M0"))]),
            ),
            Step::new(
                "live-m1-verb",
                argv("fdcare support check --json"),
                refused(8, 524),
            ),
            Step::new(
                "live-real-world",
                argv("fdcare --world real-prod-001 scope status --json"),
                refused(7, 325),
            ),
            Step::new(
                "live-reserved-act",
                argv("fdcare act attest DispositionReleased --json"),
                refused(8, 524),
            ),
            phase("seed", Expect::ok()),
            phase(
                "structure",
                paths(
                    Expect::ok(),
                    &[("/active_milestone", s("M1")), ("/main_crates", n(12))],
                ),
            ),
            phase(
                "unratified",
                paths(
                    refused(8, 524),
                    &[("/ok", JsonValue::Bool(false)), ("/counts/findings", n(1))],
                ),
            ),
            phase(
                "agent-file",
                paths(Expect::ok(), &[("/accepted", JsonValue::Bool(false))]),
            ),
            phase(
                "authorized",
                paths(
                    Expect::ok(),
                    &[
                        ("/effective", s("M1")),
                        ("/owner_exits", n(1)),
                        ("/actor", s("isolated test owner")),
                    ],
                ),
            ),
            phase(
                "history",
                paths(Expect::ok(), &[("/effective", s("M0")), ("/owner_exits", n(0))]),
            ),
            by_record("prepared-only", "the owner has not ratified it"),
            by_record("missing-owner", "it names no owner"),
            by_record("stale-row", "the admitted row is not the one it names"),
            by_record("altered-bundle", "the evidence bundle is not the one it names"),
            by_record("incomplete-gates", "the evidence bundle leaves exit criteria open"),
            by_record("open-sev0", "a Sev-0 stop is open"),
            phase(
                "skipped-predecessor",
                paths(
                    refused(8, 524),
                    &[
                        ("/counts/findings", n(2)),
                        (
                            "/findings/0/detail",
                            s("M2 is not in force: exit record of M0: it admits another milestone than the next one"),
                        ),
                    ],
                ),
            ),
            only(
                "two-active-rows",
                "exactly one milestone row may be active, and it must be M1",
            ),
            only("verb-ceiling", "the M1 row admits verbs up to M0"),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
            .to_path_buf()
    }

    /// Every fixture step of the script, on one sandbox: exit code and the reason it gives.
    #[test]
    fn only_a_matching_ratified_record_admits_m1() {
        let root = repo_root();
        let sandbox = super::super::clone_scope_temp_repo(&root, "admission").expect("sandbox");
        let run = |phase: &str| {
            let (exit, out, err) = run(phase, sandbox.path(), &root).expect(phase);
            (exit, out + &err)
        };
        assert_eq!(run("seed").0, 0);
        for step in e2e_script().steps {
            let ["xtask", "admission-fixture", phase] =
                step.argv.iter().map(String::as_str).collect::<Vec<_>>()[..]
            else {
                continue;
            };
            let (exit, text) = run(phase);
            assert_eq!(exit, step.expect.exit, "{phase}: {text}");
        }
        assert!(run("authorized").1.contains("\"effective\":\"M1\""));
        assert!(run("unratified").1.contains("exit record of M0"));
    }

    #[test]
    fn the_row_identity_covers_everything_but_the_status() {
        let parsed = parse_allowlist_file(&repo_root()).expect("allowlist");
        let row = &parsed.milestones[0];
        let same = |change: &dyn Fn(&mut super::super::MilestoneAllowlist)| {
            let mut other = row.clone();
            change(&mut other);
            admission::row_identity(&other) == admission::row_identity(row)
        };
        assert!(same(
            &|row| row.status = fdcare_core::registry::RowStatus::Tombstoned
        ));
        assert!(!same(&|row| row.id.push('x')));
        assert!(!same(&|row| row.milestone = Milestone::M1));
        assert!(!same(&|row| row.verb_ceiling = Milestone::M1));
        assert!(!same(&|row| row.max_main_crates = Some(13)));
        assert!(!same(&|row| {
            row.bins.pop();
        }));
        assert!(!same(&|row| {
            row.never_shipped_bins.clear();
        }));
        assert!(!same(&|row| {
            // One crate whose name holds two is not two crates.
            let main = row.crates.get_mut("main").expect("main");
            let last = main.pop().expect("a crate");
            main.last_mut().expect("a crate").push_str(&last);
        }));
    }
}
