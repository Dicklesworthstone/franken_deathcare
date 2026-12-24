//! Offline `e2e:m0-reads-custody` fixture for the BD-307 reads (plan §15.7, §15.8, §16.12).
//!
//! `xtask` never links `fdcare-runtime` (`INV-CX-1`), so `seed` provisions the Sim partition
//! through the never-shipped `fdcare-lab --m0-reads-custody-seed` mode inside the shared e2e
//! public sandbox: the §15.2 `S0` schedule (`build_s0_s1_s2_schedules`) committed to the case and
//! custody register cells up to the move that fills site 10's four-bay cooler. Every `fdcare`
//! phase runs the real binary with an explicit environment and forwards its envelope unchanged.
//!
//! The fixture phases compute rather than assume:
//! - `custody-fixture` runs the real `GATE-CUSTODY-00` checker
//!   (`fdcare_world::custody::evaluate_s0_s1_s2_fixture`) and folds each full schedule through the
//!   register projection, which refuses `S1` (122) and `S2` (121) on its own.
//! - `snapshot-crosscheck` folds the same `S0` prefix in memory and compares its register digests
//!   and cooler counts with what `ops snapshot` printed.
//! - `over-capacity` reads refusal 123's `fix_cmd` from `registries/refusals.toml`, fills its site
//!   placeholder with the full site the snapshot named, and runs it.
//! - `offered-verbs` checks every verb `next` proposes, and every next action and fix the reads
//!   printed, against `registries/verbs.toml` (kind read or explain) and
//!   `registries/reserved_acts.toml` (no reserved act).
//! - `head-after` and `audit` fail if any read changed the head envelope or a partition byte.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::{Digest32, SiteId};
use fdcare_core::registry::{Milestone, TomlValue, load_refusals, load_verbs, parse_toml};
use fdcare_world::custody::{NoopCustodyTraceSink, evaluate_s0_s1_s2_fixture};
use fdcare_world::registers::{
    CustodyEvent, NoopRegisterTraceSink, RegisterCellKind, RegisterPayload,
    WorldRegisterProjection, build_s0_s1_s2_schedules,
};

use crate::e2e::{Expect, JsonValue, PathPat, RefusalCode, Script, Step, parse_json};

/// Catalog world `fdcare-lab --m0-reads-custody-seed` provisions and every `fdcare` call binds.
pub const WORLD: &str = "sim:W-custody";
const TENANT: &str = "operator-custody";
pub(crate) const DIR: &str = "m0-reads-custody";
const EPOCH: &str = "8640000";
/// Every `fdcare` call appends its decision trace here (evidence for the e2e log).
pub const TRACE_LOG: &str = "m0-reads-custody/fdcare-trace.jsonl";
/// Envelopes whose next actions and fixes `offered-verbs` screens.
const SCREENED: [&str; 15] = [
    "snapshot",
    "snapshot-first",
    "snapshot-last",
    "capacity-site",
    "capacity-class",
    "case-show",
    "case-show-last",
    "board",
    "board-custody",
    "unknown-case",
    "unknown-site",
    "unknown-class",
    "unknown-flag",
    "over-capacity",
    "next",
];

const USAGE: &str = "Usage: xtask m0-reads-custody-fixture <seed|head-baseline|custody-fixture|snapshot|snapshot-first|snapshot-last|snapshot-crosscheck|capacity-site|capacity-class|case-show|case-show-last|board|board-custody|unknown-case|unknown-site|unknown-class|unknown-flag|over-capacity|next|offered-verbs|head-after|audit>\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn seed(root: &Path, repo_root: &Path) -> Result<(i32, String, String), String> {
    let lab = crate::m0_reads::lab_binary(repo_root)?;
    let out = Command::new(lab)
        .env_clear()
        .arg("--m0-reads-custody-seed")
        .arg(root.join(DIR))
        .output()
        .map_err(err)?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(err)?,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

/// `argv` (without `--json`) of the `fdcare` call a phase makes, or `None` for fixture phases.
fn fdcare_argv(phase: &str) -> Option<Vec<String>> {
    let argv: Vec<&str> = match phase {
        "head-baseline" | "head-after" => vec!["ledger", "head"],
        "snapshot" => vec!["ops", "snapshot"],
        "snapshot-first" => vec!["ops", "snapshot", "--limit", "3"],
        "capacity-site" => vec!["ops", "capacity", "show", "--site", "S-10"],
        "capacity-class" => vec!["ops", "capacity", "show", "--class", "cooler-bay"],
        "case-show" => vec!["case", "show", "C-1-3"],
        "case-show-last" => vec!["case", "show", "C-1-4"],
        "board" => vec!["case", "board"],
        "board-custody" => vec!["case", "board", "--focus", "custody"],
        "unknown-case" => vec!["case", "show", "C-1-9"],
        "unknown-site" => vec!["ops", "capacity", "show", "--site", "S-11"],
        "unknown-class" => vec!["ops", "capacity", "show", "--site", "S-10", "--class", "bariatric"],
        "unknown-flag" => vec!["case", "show", "C-1-3", "--jsn"],
        "next" => vec!["next", "--count", "50"],
        _ => return None,
    };
    Some(argv.into_iter().map(str::to_owned).collect())
}

/// Run `fdcare <argv> --json` bound to [`WORLD`] with the sandbox root as working directory.
fn invoke(root: &Path, binary: &Path, argv: &[String]) -> Result<(i32, String, String), String> {
    invoke_at(root, binary, argv, EPOCH)
}

pub(crate) fn invoke_at(
    root: &Path,
    binary: &Path,
    argv: &[String],
    epoch: &str,
) -> Result<(i32, String, String), String> {
    let dir = root.join(DIR);
    // Resolve FDCARE_BIN in the caller's directory before switching to the sandbox.
    let binary = binary.canonicalize().map_err(err)?;
    if !binary.is_file() {
        return Err("FDCARE_BIN must name a file".into());
    }
    let mut command = crate::refusals::fdcare_command(&binary);
    command.env_clear().current_dir(root).args(argv);
    // A sealed case link already supplies both flags. Follow its exact
    // argument vector without silently supplying a missing world binding.
    if !argv.iter().any(|arg| arg == "--json") {
        command.arg("--json");
    }
    if !argv.iter().any(|arg| arg == "--world") {
        command.env("FDCARE_WORLD", WORLD);
    }
    let output = command
        .env("FDCARE_WORLD_CATALOG", dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", dir.join("keys.toml"))
        .env("FDCARE_TENANT", TENANT)
        .env("FDCARE_TRACE_LOG", root.join(TRACE_LOG))
        .envs([crate::e2e::run::TRACE_KEY])
        .env("SOURCE_DATE_EPOCH", epoch)
        .output()
        .map_err(err)?;
    Ok((
        output.status.code().unwrap_or(5),
        String::from_utf8(output.stdout).map_err(err)?,
        String::from_utf8(output.stderr).map_err(err)?,
    ))
}

/// BLAKE3 over every partition file's relative path and bytes, in path order.
pub(crate) fn partition_digest(root: &Path) -> Result<String, String> {
    let base = root.join(DIR).join("ledger");
    let mut files = Vec::new();
    let mut stack = vec![base.clone()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).map_err(err)? {
            let path = entry.map_err(err)?.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    let mut preimage = Vec::new();
    for path in files {
        let rel = path.strip_prefix(&base).map_err(err)?;
        let bytes = fs::read(&path).map_err(err)?;
        preimage.extend_from_slice(rel.to_string_lossy().as_bytes());
        preimage.push(0);
        preimage.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        preimage.extend_from_slice(&bytes);
    }
    Ok(Digest32::blake3(&preimage).to_hex())
}

/// Walk an object path in a parsed envelope.
fn at<'a>(value: &'a JsonValue, path: &[&str]) -> Option<&'a JsonValue> {
    path.iter()
        .try_fold(value, |v, key| v.as_object().and_then(|o| o.get(*key)))
}

fn saved(root: &Path, phase: &str) -> Result<JsonValue, String> {
    let raw = fs::read_to_string(root.join(DIR).join(format!("{phase}.json")))
        .map_err(|e| format!("phase '{phase}' has not run: {e}"))?;
    parse_json(raw.trim()).map_err(err)
}

/// The `S0` events the seed commits: through the first `MoveStorage`, when site 10 is full.
fn s0_prefix() -> Result<Vec<RegisterPayload>, String> {
    let [s0, _, _] = build_s0_s1_s2_schedules();
    let mut out = Vec::new();
    for event in s0.all_events() {
        let last = matches!(event, RegisterPayload::Custody(CustodyEvent::MoveStorage { .. }));
        out.push(event);
        if last {
            return Ok(out);
        }
    }
    Err("the S0 schedule has no MoveStorage event".into())
}

/// `GATE-CUSTODY-00`: the real checker over `S0`/`S1`/`S2`, the count-only control, and the
/// register projection's own verdict on each full schedule.
fn custody_fixture() -> Result<String, String> {
    let verdicts = evaluate_s0_s1_s2_fixture(&mut NoopCustodyTraceSink);
    let schedules = build_s0_s1_s2_schedules();
    let mut rows = Vec::new();
    let mut count_only_passes_all = true;
    for ((control, checked), schedule) in verdicts.iter().zip(schedules.iter()) {
        if control.schedule_id != schedule.id || checked.schedule_id != schedule.id {
            return Err("checker verdicts are out of schedule order".into());
        }
        count_only_passes_all &= control.passed;
        let mut projection = WorldRegisterProjection::new();
        let register_refusal = schedule
            .all_events()
            .iter()
            .find_map(|e| projection.apply_payload(e, &mut NoopRegisterTraceSink).err())
            .map_or_else(
                || "null".to_owned(),
                |r| format!("\"FDCARE-REF-{:03}\"", r.code()),
            );
        let flagged: Vec<String> = checked
            .flagged_discrepancies
            .iter()
            .map(|k| format!("\"{k:?}\""))
            .collect();
        let refusals: Vec<String> = checked
            .refusal_codes
            .iter()
            .map(|c| format!("\"FDCARE-REF-{c:03}\""))
            .collect();
        let tuples: Vec<String> = control
            .daily_tuples
            .iter()
            .map(|t| {
                format!(
                    "[{},{},{},{}]",
                    t.intake, t.disposed, t.occupancy, t.refrigerated
                )
            })
            .collect();
        rows.push(format!(
            "{{\"id\":\"{:?}\",\"checker_flags\":{},\"ex1_body_hours\":{},\"flagged\":[{}],\"checker_refusals\":[{}],\"count_only_passes\":{},\"daily_tuples\":[{}],\"register_refusal\":{register_refusal}}}",
            schedule.id,
            !checked.passed,
            checked.ex1_body_hours,
            flagged.join(","),
            refusals.join(","),
            control.passed,
            tuples.join(","),
        ));
    }
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"custody-fixture\",\"provenance\":\"Sim\",\"checker\":\"fdcare_world::custody::evaluate_s0_s1_s2_fixture\",\"count_only_passes_all\":{count_only_passes_all},\"schedules\":[{}]}}\n",
        rows.join(",")
    ))
}

/// Compare what `ops snapshot` printed with an in-memory fold of the same `S0` prefix.
fn snapshot_crosscheck(root: &Path) -> Result<String, String> {
    let snapshot = saved(root, "snapshot")?;
    let printed = |path: &[&str]| -> Result<String, String> {
        let mut full = vec!["data", "snapshot"];
        full.extend_from_slice(path);
        at(&snapshot, &full)
            .and_then(JsonValue::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("ops snapshot printed no {}", full.join(".")))
    };
    let mut fold = WorldRegisterProjection::new();
    for event in s0_prefix()? {
        fold.apply_payload(&event, &mut NoopRegisterTraceSink)
            .map_err(|e| format!("the S0 prefix refused in memory: {e}"))?;
    }
    let mut mismatches = Vec::new();
    for (name, cell) in [
        ("custody", RegisterCellKind::Custody),
        ("case", RegisterCellKind::Case),
        ("space", RegisterCellKind::Space),
        ("contract", RegisterCellKind::Contract),
        ("trust", RegisterCellKind::Trust),
    ] {
        if printed(&["registers", name])? != fold.cell_state_digest(cell).to_hex() {
            mismatches.push(name);
        }
    }
    if printed(&["state_digest"])? != fold.state_digest().to_hex() {
        mismatches.push("state_digest");
    }
    let site = SiteId::mint(10);
    let rated = fold.cooler_capacity.get(&site).copied().ok_or("S0 rates no site 10")?;
    let occupied = fold.refrigerated_occupancy(site);
    if printed(&["counts", "refrigerated"])? != occupied.to_string() {
        mismatches.push("refrigerated");
    }
    if printed(&["counts", "cases"])? != fold.cases.len().to_string() {
        mismatches.push("cases");
    }
    if !mismatches.is_empty() {
        return Err(format!(
            "ops snapshot disagrees with the in-memory S0 fold on {}",
            mismatches.join(", ")
        ));
    }
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"snapshot-crosscheck\",\"provenance\":\"Sim\",\"registers_match\":true,\"state_digest_matches\":true,\"site\":\"S-10\",\"rated_bays\":\"{rated}\",\"refrigerated\":\"{occupied}\",\"at_capacity\":{}}}\n",
        occupied >= rated
    ))
}

/// Refusal 123's `fix_cmd` from the refusal registry, its site placeholder filled with the full
/// site the snapshot named.
fn over_capacity_argv(root: &Path, repo_root: &Path) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(repo_root.join("registries/refusals.toml")).map_err(err)?;
    let rows = load_refusals(&parse_toml(&text).map_err(err)?, Milestone::M0).map_err(err)?;
    let fix = rows
        .iter()
        .find(|r| r.code == 123)
        .and_then(|r| r.fix_cmd.clone())
        .ok_or("refusal 123 has no fix_cmd")?;
    let snapshot = saved(root, "snapshot")?;
    let full = at(&snapshot, &["data", "snapshot", "sites"])
        .and_then(JsonValue::as_array)
        .unwrap_or_default()
        .iter()
        .find(|s| at(s, &["at_capacity"]).and_then(JsonValue::as_bool) == Some(true))
        .and_then(|s| at(s, &["site"]).and_then(JsonValue::as_str))
        .ok_or("the snapshot names no site at capacity")?
        .to_owned();
    let mut tokens = fix.split_whitespace();
    if tokens.next() != Some("fdcare") {
        return Err(format!("refusal 123's fix_cmd is not an fdcare command: {fix}"));
    }
    let mut argv = Vec::new();
    let mut after_site = false;
    for token in tokens {
        argv.push(if after_site && token == "S" {
            full.clone()
        } else {
            token.to_owned()
        });
        after_site = token == "--site";
    }
    if !argv.contains(&full) {
        return Err(format!("refusal 123's fix_cmd names no --site placeholder: {fix}"));
    }
    Ok(argv)
}

/// Verb names in the active M0 registry by kind, and every reserved act id.
fn registries(repo_root: &Path) -> Result<(BTreeMap<String, String>, BTreeSet<String>), String> {
    let verbs = fs::read_to_string(repo_root.join("registries/verbs.toml")).map_err(err)?;
    let kinds = load_verbs(&parse_toml(&verbs).map_err(err)?, Milestone::M0)
        .map_err(err)?
        .into_iter()
        .map(|v| (v.name, v.kind))
        .collect();
    let acts = fs::read_to_string(repo_root.join("registries/reserved_acts.toml")).map_err(err)?;
    let doc = parse_toml(&acts).map_err(err)?;
    let reserved = doc
        .get("act")
        .and_then(TomlValue::as_array)
        .ok_or("reserved_acts.toml has no act rows")?
        .iter()
        .filter_map(|row| row.as_table()?.get("id")?.as_str().map(str::to_owned))
        .collect();
    Ok((kinds, reserved))
}

/// Every verb the reads offered (next moves, next actions, fixes) is a read or explain verb of the
/// active registry and names no reserved act.
fn offered_verbs(root: &Path, repo_root: &Path) -> Result<String, String> {
    let (kinds, reserved) = registries(repo_root)?;
    let mut offered: Vec<(String, Vec<String>)> = Vec::new();
    let command = |c: &JsonValue| -> Option<(String, Vec<String>)> {
        let verb = at(c, &["verb"])?.as_str()?.to_owned();
        let argv = at(c, &["argv"])?
            .as_array()?
            .iter()
            .filter_map(|a| a.as_str().map(str::to_owned))
            .collect();
        Some((verb, argv))
    };
    for phase in SCREENED {
        let envelope = saved(root, phase)?;
        for action in at(&envelope, &["next_actions"])
            .and_then(JsonValue::as_array)
            .unwrap_or_default()
        {
            offered.extend(at(action, &["command"]).and_then(command));
        }
        offered.extend(at(&envelope, &["refusal", "fix_cmd"]).and_then(command));
    }
    let next = saved(root, "next")?;
    let moves = at(&next, &["data", "next", "moves"])
        .and_then(JsonValue::as_array)
        .ok_or("next printed no moves")?;
    offered.extend(moves.iter().filter_map(command));
    let proposed = at(&next, &["data", "next", "reserved_acts_proposed"])
        .and_then(JsonValue::as_str)
        .ok_or("next printed no reserved_acts_proposed")?
        .to_owned();
    let mut bad = Vec::new();
    for (verb, argv) in &offered {
        let kind = kinds.get(verb).map(String::as_str);
        let names_act = reserved.contains(verb) || argv.iter().any(|a| reserved.contains(a));
        if !matches!(kind, Some("read" | "explain")) || names_act {
            bad.push(format!("{verb} ({})", kind.unwrap_or("not an active verb")));
        }
    }
    if !bad.is_empty() {
        return Err(format!("offered a verb that is not a read: {}", bad.join(", ")));
    }
    let distinct: BTreeSet<&str> = offered.iter().map(|(v, _)| v.as_str()).collect();
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"offered-verbs\",\"provenance\":\"Sim\",\"offered\":{},\"next_moves\":{},\"distinct_verbs\":{},\"all_read_or_explain\":true,\"reserved_acts_offered\":0,\"next_reserved_acts_proposed\":\"{proposed}\",\"reserved_acts_screened\":{}}}\n",
        offered.len(),
        moves.len(),
        distinct.len(),
        reserved.len()
    ))
}

fn audit(root: &Path) -> Result<String, String> {
    let before = fs::read_to_string(root.join(DIR).join("partition-baseline.txt")).map_err(err)?;
    let partition_unchanged = before == partition_digest(root)?;
    if !partition_unchanged {
        return Err("a read changed partition bytes".into());
    }
    let trace = fs::read_to_string(root.join(TRACE_LOG)).map_err(err)?;
    let decisions: Vec<&str> = trace
        .lines()
        .filter(|l| l.contains("\"event\":\"custody_read_decision\""))
        .collect();
    let shown = |verb: &str| {
        decisions
            .iter()
            .any(|l| l.contains(&format!("\"verb\":\"{verb}\",\"decision\":\"shown\"")))
    };
    let all_shown = shown("case show") && shown("ops snapshot") && shown("ops capacity show");
    let refused = decisions
        .iter()
        .filter(|l| l.contains("\"decision\":\"refused\",\"code\":\"FDCARE-REF-346\""))
        .count();
    let labels_absent = decisions
        .iter()
        .all(|l| !l.contains("C-1-") && !l.contains("U-10"));
    let tenant_absent = !trace.contains(TENANT);
    if !(all_shown && refused >= 3 && labels_absent && tenant_absent) {
        return Err(format!(
            "decision trace incomplete or leaking: shown={all_shown} refused={refused} labels_absent={labels_absent} tenant_absent={tenant_absent}"
        ));
    }
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"audit\",\"provenance\":\"Sim\",\"partition_unchanged\":{partition_unchanged},\"decisions\":{},\"shown_traced\":{all_shown},\"refusals_traced\":{refused},\"case_and_unit_labels_absent\":{labels_absent},\"tenant_absent\":{tenant_absent}}}\n",
        decisions.len()
    ))
}

/// Execute a fixture phase against an explicit e2e sandbox, without modifying process globals.
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    let root = match world_dir.canonicalize() {
        Ok(root) => root,
        Err(e) => {
            return (5, String::new(), format!("m0-reads-custody fixture: sandbox: {e}\n"));
        }
    };
    let ok = |out: String| (0, out, String::new());
    let result = match phase.as_str() {
        "seed" => seed(&root, repo_root),
        "custody-fixture" => custody_fixture().map(ok),
        "snapshot-crosscheck" => snapshot_crosscheck(&root).map(ok),
        "offered-verbs" => offered_verbs(&root, repo_root).map(ok),
        "audit" => audit(&root).map(ok),
        _ => run_phase(&root, repo_root, phase, fdcare_bin),
    };
    result.unwrap_or_else(|e| (5, String::new(), format!("m0-reads-custody fixture failed: {e}\n")))
}

fn run_phase(
    root: &Path,
    repo_root: &Path,
    phase: &str,
    fdcare_bin: Option<&Path>,
) -> Result<(i32, String, String), String> {
    let argv = match phase {
        "over-capacity" => over_capacity_argv(root, repo_root)?,
        "snapshot-last" => {
            let first = saved(root, "snapshot-first")?;
            let cursor = at(&first, &["page", "next_cursor"])
                .and_then(JsonValue::as_str)
                .filter(|value| !value.is_empty())
                .ok_or("first snapshot page offers no continuation")?;
            vec![
                "ops".into(),
                "snapshot".into(),
                "--limit".into(),
                "3".into(),
                "--cursor".into(),
                cursor.to_owned(),
            ]
        }
        _ => fdcare_argv(phase).ok_or_else(|| format!("unknown phase\n{USAGE}"))?,
    };
    let binary = fdcare_bin.ok_or("the real fdcare binary is required (FDCARE_BIN)")?;
    let (exit, stdout, stderr) = invoke(root, binary, &argv)?;
    let dir = root.join(DIR);
    match phase {
        "head-baseline" => {
            fs::write(dir.join("head-baseline.json"), &stdout).map_err(err)?;
            fs::write(dir.join("partition-baseline.txt"), partition_digest(root)?).map_err(err)?;
        }
        "head-after" => {
            let before = fs::read_to_string(dir.join("head-baseline.json")).map_err(err)?;
            if before != stdout {
                return Err("ledger head changed across the reads".into());
            }
        }
        _ => fs::write(dir.join(format!("{phase}.json")), &stdout).map_err(err)?,
    }
    Ok((exit, stdout, stderr))
}

/// Driver entry point used by the real xtask executable inside the shared harness.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/m0-reads-custody-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (5, String::new(), format!("m0-reads-custody fixture: sandbox: {e}\n"));
    }
    let fdcare = std::env::var_os("FDCARE_BIN").map(PathBuf::from);
    execute_in_sandbox(args, &world_dir, repo_root, fdcare.as_deref())
}

/// `e2e:m0-reads-custody`: the three BD-307 reads on the seeded `S0` partition.
#[must_use]
pub fn e2e_script() -> Script {
    let step = |name: &str, phase: &str, expect: Expect| {
        Step::new(
            name,
            vec!["xtask".into(), "m0-reads-custody-fixture".into(), phase.into()],
            expect,
        )
    };
    let expect = |exit: i32, paths: &[(&str, JsonValue)]| -> Expect {
        paths
            .iter()
            .try_fold(Expect::ok().with_exit(exit), |e, (ptr, v)| {
                e.with_json_path(ptr, v.clone())
            })
            .expect("m0-reads-custody expectation")
    };
    let refuse = |code: u16, exit: i32, paths: &[(&str, JsonValue)]| -> Expect {
        let mut all = vec![
            ("/exit", JsonValue::Int(exit.into())),
            ("/refusal/code", JsonValue::str(format!("FDCARE-REF-{code:03}"))),
        ];
        all.extend(paths.iter().cloned());
        expect(exit, &all).with_refusal(RefusalCode::from_u16(code))
    };
    let s = JsonValue::str;
    let t = JsonValue::Bool(true);
    let f = JsonValue::Bool(false);
    Script {
        name: "m0-reads-custody".to_owned(),
        description: "BD-307 custody and ops reads on a Sim partition holding the §15.2 S0 schedule through a full cooler: GATE-CUSTODY-00 checker flags S1 (EX-1 30 body-h) and S2 (IdentityMismatch) while the count-only control passes all three; ops snapshot cross-checked against an in-memory fold; ops capacity show by site and class; refusal 123's fix target run on the full site; case show and case board; unknown case/site/class/flag 346 with nearest; every offered verb a read and no reserved act; head and partition bytes unchanged, check-envelopes".to_owned(),
        world_id: "sim-m0-reads-custody-001".to_owned(),
        seed: 307,
        steps: vec![
            step(
                "seed-partition",
                "seed",
                expect(0, &[
                    ("/ok", t.clone()),
                    ("/provenance", s("Sim")),
                    ("/world", s(WORLD)),
                    ("/fixture", s("S0Clean")),
                    ("/site", s("S-10")),
                    ("/rated_bays", s("4")),
                    ("/refrigerated", s("4")),
                ]),
            ),
            step(
                "head-baseline",
                "head-baseline",
                expect(0, &[("/verb", s("ledger head"))]),
            ),
            step(
                "gate-custody-00-s0-s1-s2",
                "custody-fixture",
                expect(0, &[
                    ("/count_only_passes_all", t.clone()),
                    ("/schedules/0/id", s("S0Clean")),
                    ("/schedules/0/checker_flags", f.clone()),
                    ("/schedules/0/ex1_body_hours", JsonValue::Int(0)),
                    ("/schedules/0/count_only_passes", t.clone()),
                    ("/schedules/0/register_refusal", JsonValue::Null),
                    ("/schedules/1/id", s("S1Ambient30hBreach")),
                    ("/schedules/1/checker_flags", t.clone()),
                    ("/schedules/1/ex1_body_hours", JsonValue::Int(30)),
                    ("/schedules/1/count_only_passes", t.clone()),
                    ("/schedules/1/register_refusal", s("FDCARE-REF-122")),
                    ("/schedules/2/id", s("S2TokenSwap")),
                    ("/schedules/2/checker_flags", t.clone()),
                    ("/schedules/2/flagged/0", s("IdentityMismatch")),
                    ("/schedules/2/count_only_passes", t.clone()),
                    ("/schedules/2/register_refusal", s("FDCARE-REF-121")),
                ]),
            ),
            step(
                "ops-snapshot",
                "snapshot",
                expect(0, &[
                    ("/verb", s("ops snapshot")),
                    ("/data/snapshot/version_cell", s("CELL-OPJ")),
                    ("/data/snapshot/counts/cases", s("4")),
                    ("/data/snapshot/counts/refrigerated", s("4")),
                    ("/data/snapshot/sites/0/site", s("S-10")),
                    ("/data/snapshot/sites/0/at_capacity", t.clone()),
                    ("/data/snapshot/reservations/provisioned", f.clone()),
                    ("/data/snapshot/arrivals", JsonValue::Null),
                    ("/holds/0/id", s("G-HOLD:S-10")),
                    ("/next_actions/0/command/verb", s("ops capacity show")),
                    ("/flags/execution_authorized", f.clone()),
                ]),
            ),
            step(
                "snapshot-matches-fold",
                "snapshot-crosscheck",
                expect(0, &[
                    ("/registers_match", t.clone()),
                    ("/state_digest_matches", t.clone()),
                    ("/at_capacity", t.clone()),
                ]),
            ),
            step(
                "discover-first-three-cases",
                "snapshot-first",
                expect(0, &[
                    ("/verb", s("ops snapshot")),
                    ("/data/snapshot/counts/cases", s("4")),
                    ("/data/snapshot/cases_listed", s("3")),
                    ("/data/snapshot/cases/0/case", s("C-1-1")),
                    ("/data/snapshot/cases/2/case", s("C-1-3")),
                    ("/page/truncated", t.clone()),
                    ("/holds/0/id", s("G-HOLD:S-10")),
                    ("/flags/execution_authorized", f.clone()),
                ]),
            ),
            step(
                "discover-last-case-and-full-site",
                "snapshot-last",
                expect(0, &[
                    ("/verb", s("ops snapshot")),
                    ("/data/snapshot/counts/cases", s("4")),
                    ("/data/snapshot/cases_listed", s("1")),
                    ("/data/snapshot/cases/0/case", s("C-1-4")),
                    ("/data/snapshot/sites/0/site", s("S-10")),
                    ("/holds/0/id", s("G-HOLD:S-10")),
                    ("/page/truncated", f.clone()),
                    ("/page/next_cursor", JsonValue::Null),
                    ("/flags/execution_authorized", f.clone()),
                ]),
            ),
            step(
                "capacity-by-site",
                "capacity-site",
                expect(0, &[
                    ("/verb", s("ops capacity show")),
                    ("/data/capacity/sites/0/rated_bays", s("4")),
                    ("/data/capacity/sites/0/refrigerated_occupancy", s("4")),
                    ("/data/capacity/sites/0/free_bays", s("0")),
                    ("/data/capacity/sites/0/g_hold", s("refuses-next")),
                    (
                        "/data/capacity/sites/0/next_refrigerated_admission_refusal",
                        s("FDCARE-REF-123"),
                    ),
                ]),
            ),
            step(
                "capacity-by-class-152-fix-form",
                "capacity-class",
                expect(0, &[
                    ("/data/capacity/class_filter", s("cooler-bay")),
                    ("/data/capacity/sites/0/site", s("S-10")),
                ]),
            ),
            step(
                "case-show",
                "case-show",
                expect(0, &[
                    ("/verb", s("case show")),
                    ("/data/case/case", s("C-1-3")),
                    ("/data/case/site", s("S-10")),
                    ("/data/custody/units/0/state", s("InCustody")),
                    ("/data/custody/units/0/bay", s("B-4")),
                    ("/data/custody/units/0/environment", s("Refrigerated")),
                ]),
            ),
            step(
                "case-show-another",
                "case-show-last",
                expect(0, &[
                    ("/data/case/case", s("C-1-4")),
                    ("/data/custody/units/0/bay", s("B-3")),
                ]),
            ),
            // Every S0 unit is refrigerated by now, so no clock runs and the board falls back to
            // case order; nothing is in transfer, unknown, disputed or objected to.
            step(
                "case-board",
                "board",
                expect(0, &[
                    ("/verb", s("case board")),
                    ("/data/board/open_cases", s("4")),
                    ("/data/board/matching", s("4")),
                    ("/data/board/past_due_clocks", s("0")),
                    ("/data/board/cases/0/case", s("C-1-1")),
                    ("/data/board/cases/0/custody/InCustody", s("1")),
                    ("/data/board/cases/3/case", s("C-1-4")),
                    ("/data/board/cases/3/next_clock", JsonValue::Null),
                    ("/next_actions/0/command/verb", s("case show")),
                    ("/next_actions/0/command/argv/0", s("C-1-1")),
                ]),
            ),
            step(
                "case-board-nothing-blocked",
                "board-custody",
                expect(0, &[
                    ("/data/board/focus", s("custody")),
                    ("/data/board/open_cases", s("4")),
                    ("/data/board/matching", s("0")),
                    ("/next_actions/0/command/verb", s("ops snapshot")),
                ]),
            ),
            step(
                "unknown-case-346",
                "unknown-case",
                refuse(346, 2, &[
                    ("/refusal/fix_cmd/verb", s("case show")),
                    ("/refusal/fix_cmd/argv/0", s("C-1-1")),
                    ("/data/nearest", s("C-1-1")),
                ]),
            ),
            step(
                "unknown-site-346",
                "unknown-site",
                refuse(346, 2, &[
                    ("/refusal/fix_cmd/verb", s("ops capacity show")),
                    ("/refusal/fix_cmd/argv/1", s("S-10")),
                    ("/data/nearest", s("S-10")),
                ]),
            ),
            step(
                "unknown-class-346",
                "unknown-class",
                refuse(346, 2, &[
                    ("/refusal/fix_cmd/argv/3", s("cooler-bay")),
                    ("/data/nearest", s("cooler-bay")),
                ]),
            ),
            step(
                "unknown-flag-346",
                "unknown-flag",
                refuse(346, 2, &[
                    ("/refusal/fix_cmd/verb", s("case show")),
                    ("/refusal/fix_cmd/argv/1", s("--json")),
                ]),
            ),
            step(
                "over-capacity-123-fix-target",
                "over-capacity",
                expect(0, &[
                    ("/verb", s("ops capacity show")),
                    ("/data/capacity/sites/0/site", s("S-10")),
                    ("/data/capacity/sites/0/at_capacity", t.clone()),
                    (
                        "/data/capacity/sites/0/next_refrigerated_admission_refusal",
                        s("FDCARE-REF-123"),
                    ),
                ]),
            ),
            // Bound orientation exits 4: doctor reports degraded components (see e2e:orientation-m0).
            step(
                "next",
                "next",
                expect(4, &[
                    ("/verb", s("next")),
                    ("/data/next/reserved_acts_proposed", s("0")),
                ]),
            ),
            step(
                "offered-verbs-are-reads",
                "offered-verbs",
                expect(0, &[
                    ("/all_read_or_explain", t.clone()),
                    ("/reserved_acts_offered", JsonValue::Int(0)),
                    ("/next_reserved_acts_proposed", s("0")),
                ]),
            ),
            step(
                "head-unchanged",
                "head-after",
                expect(0, &[("/verb", s("ledger head"))]),
            ),
            step(
                "audit-no-writes",
                "audit",
                expect(0, &[
                    ("/partition_unchanged", t.clone()),
                    ("/shown_traced", t.clone()),
                    ("/case_and_unit_labels_absent", t.clone()),
                    ("/tenant_absent", t),
                ])
                .with_evidence(PathPat::Exact(TRACE_LOG.to_owned())),
            ),
            Step::new(
                "check-envelopes",
                vec!["xtask".to_owned(), "check-envelopes".to_owned()],
                Expect::ok(),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::e2e::{validate_argv, validate_world_id};

    #[test]
    fn the_checker_phase_reports_the_gate_custody_00_verdicts() {
        let out = custody_fixture().unwrap();
        let parsed = parse_json(out.trim()).unwrap();
        let schedule = |i: usize, key: &str| {
            at(&parsed, &["schedules"])
                .and_then(JsonValue::as_array)
                .and_then(|a| a.get(i))
                .and_then(|s| at(s, &[key]))
                .cloned()
                .unwrap()
        };
        assert_eq!(schedule(0, "checker_flags"), JsonValue::Bool(false));
        assert_eq!(schedule(1, "ex1_body_hours"), JsonValue::Int(30));
        assert_eq!(schedule(1, "register_refusal"), JsonValue::str("FDCARE-REF-122"));
        assert_eq!(schedule(2, "register_refusal"), JsonValue::str("FDCARE-REF-121"));
        assert_eq!(
            at(&parsed, &["count_only_passes_all"]),
            Some(&JsonValue::Bool(true))
        );
    }

    #[test]
    fn argv_and_registries_cover_the_phases() {
        assert_eq!(s0_prefix().unwrap().len(), 10);
        assert!(fdcare_argv("seed").is_none() && fdcare_argv("audit").is_none());
        // Two calls consume the earlier response: refusal 123 and the list continuation.
        for phase in SCREENED
            .iter()
            .filter(|p| !matches!(**p, "over-capacity" | "snapshot-last"))
        {
            assert!(fdcare_argv(phase).is_some(), "{phase}");
        }
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let (kinds, reserved) = registries(&repo).unwrap();
        for verb in ["case board", "case show", "ops snapshot", "ops capacity show", "next", "ledger head"] {
            assert_eq!(kinds.get(verb).map(String::as_str), Some("read"), "{verb}");
        }
        assert!(reserved.contains("CaseAccepted"));
        let script = e2e_script();
        validate_world_id(&script.world_id).unwrap();
        for step in &script.steps {
            validate_argv(&step.argv).unwrap();
        }
    }

    #[test]
    fn phases_refuse_without_a_seed_or_binary() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/test-tmp")
            .join(format!("m0-reads-custody-unit-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert!(invoke(&dir, &dir.join("missing-fdcare"), &[]).is_err());
        assert!(invoke(&dir, &dir, &[]).unwrap_err().contains("FDCARE_BIN"));
        assert!(
            run_phase(&dir, &dir, "snapshot-last", None)
                .unwrap_err()
                .contains("snapshot-first")
        );
        let (code, _, stderr) = execute_in_sandbox(&["snapshot".to_owned()], &dir, &dir, None);
        assert_eq!(code, 5);
        assert!(stderr.contains("FDCARE_BIN"), "{stderr}");
        let (code, _, stderr) =
            execute_in_sandbox(&["snapshot-crosscheck".to_owned()], &dir, &dir, None);
        assert_eq!(code, 5);
        assert!(stderr.contains("has not run"), "{stderr}");
        let (code, _, usage) = execute_in_sandbox(&[], &dir, &dir, None);
        assert_eq!(code, 2);
        assert!(usage.contains("m0-reads-custody-fixture"));
    }
}
