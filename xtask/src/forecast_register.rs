//! Offline `e2e:forecast-register` fixture for `BD-061` (`forecast register|resolve|score|ledger|due|lanes`,
//! `tape show|status`, `key show`; `221`, `222`, `226`, `228`, `234`, `246`).
//!
//! Seeds a real Sim `FilesystemStore` partition (`CELL-FCST` + `CELL-TAPE`) through
//! `fdcare-lab --forecast-register-seed` (`xtask` never links `fdcare-runtime` per `INV-CX-1`),
//! then invokes the compiled `fdcare` binary across every acceptance path of `BD-061`:
//! - idempotent historical retry AND live double registration (identical digest, single ledger entry);
//! - certified lane coverage and both linked queues at the same live forecast heads and instant;
//! - late registration (`221`), missing baseline (`222`), below-`min_mass` probability (`228`) before resolution;
//! - cross-lane pooled scoring refusal (`226`) vs fresh single-lane score (`0`);
//! - `tape show` & `tape status` read-only with vintage/digests (`0` fresh, exit `4` `Stale` when past max age);
//! - gate-eligible scoring on a stale lane refused `234` (`SourceStale`, exit `6`);
//! - `key show` classification (`0`) and sealed `WorldDecedentKey` / `WDK-*` refusal (`246`, zero echo);
//! - `CELL-TAPE` byte-level immutability across all read-only verbs.

#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;
use std::process::Command;

use fdcare_claim::envelope::{
    Envelope, JsonObject, JsonValue as Field, VerifyOptions, parse_dc_instant_rfc3339,
};
use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::registry::{TomlValue, parse_toml};

use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step, parse_json};

const DIR: &str = "forecast-register";
const WORLD: &str = "sim:W-fcst-e2e";
const TENANT: &str = "operator-fcst";
/// Fresh clock (`T0 + 40_000s`, well inside 45-day max age).
pub(crate) const FRESH_EPOCH: Option<&str> = Some("8640000");
/// Stale clock (`T0 + 10_000_000s` ≈ 115.7 days, past 45-day max age).
const STALE_EPOCH: Option<&str> = Some("18600000");

const USAGE: &str = "Usage: xtask forecast-register-fixture <seed|hist-retry-1|hist-retry-2|late-221|no-baseline-222|low-mass-228|live-idempotent|pooled-score-226|score-fresh|tape-show-live|tape-status-stale|score-stale-234|resolve-refused-318|queue-filters|lanes|key-show-and-audit|kpi-vector>\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

struct Fixtures {
    question: String,
    resolved_forecast_id: String,
    old_template: String,
    late_template: String,
    live_base_template: String,
    live_primary_template: String,
}

fn load_fixtures(dir: &Path) -> Result<Fixtures, String> {
    let raw = fs::read_to_string(dir.join("fixtures.toml")).map_err(err)?;
    let doc = parse_toml(&raw).map_err(err)?;
    let get = |k: &str| {
        doc.get(k)
            .and_then(TomlValue::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("fixtures.toml missing '{k}'"))
    };
    Ok(Fixtures {
        question: get("question")?,
        resolved_forecast_id: get("resolved_forecast_id")?,
        old_template: get("old_template")?,
        late_template: get("late_template")?,
        live_base_template: get("live_base_template")?,
        live_primary_template: get("live_primary_template")?,
    })
}

pub(crate) fn invoke_fdcare(
    root: &Path,
    fdcare_bin: &Path,
    argv: &[&str],
    epoch: Option<&str>,
) -> Result<(i32, String, String), String> {
    let resolved_fdcare = crate::m0_reads::validate_fdcare_bin(fdcare_bin)?;
    let dir = root.join(DIR);
    let out = Command::new(&resolved_fdcare)
        .env_clear()
        .current_dir(root)
        .args(argv)
        .args((!argv.contains(&"--json")).then_some("--json"))
        .env("FDCARE_WORLD", WORLD)
        .env("FDCARE_WORLD_CATALOG", dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", dir.join("keys.toml"))
        .env("FDCARE_TENANT", TENANT)
        .env("FDCARE_TRACE_LOG", dir.join("fdcare-trace.jsonl"))
        .envs([crate::e2e::run::TRACE_KEY])
        .envs(epoch.map(|value| ("SOURCE_DATE_EPOCH", value)))
        .output()
        .map_err(err)?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(err)?,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

fn tape_cell_digest(dir: &Path) -> Result<String, String> {
    let mut files = Vec::new();
    let base = dir.join("ledger");
    let mut stack = vec![base.clone()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).map_err(err)? {
            let p = entry.map_err(err)?.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.to_string_lossy().contains("tape") {
                files.push(p);
            }
        }
    }
    files.sort();
    let mut pre = Vec::new();
    for p in files {
        let rel = p.strip_prefix(&base).map_err(err)?;
        pre.extend_from_slice(rel.to_string_lossy().as_bytes());
        pre.push(0);
        pre.extend_from_slice(&fs::read(&p).map_err(err)?);
        pre.push(0);
    }
    Ok(Digest32::blake3(&pre).to_hex())
}

fn register_call(
    root: &Path,
    fdcare_bin: &Path,
    template: &str,
    question: &str,
    dist_file: &str,
) -> Result<(i32, String, String), String> {
    let dist_path = root.join(DIR).join(dist_file);
    let dist_str = dist_path.to_str().ok_or("non-utf8 dist path")?;
    invoke_fdcare(
        root,
        fdcare_bin,
        &[
            "forecast",
            "register",
            "--template",
            template,
            "--question",
            question,
            "--dist",
            dist_str,
            "--rule",
            "strict",
            "--baseline",
            "seasonal-naive",
        ],
        FRESH_EPOCH,
    )
}

fn run_live_idempotent(
    root: &Path,
    fdcare_bin: &Path,
    fx: &Fixtures,
) -> Result<(i32, String, String), String> {
    let (c_base, o_base, e_base) = register_call(
        root,
        fdcare_bin,
        &fx.live_base_template,
        &fx.question,
        "dist_ok.json",
    )?;
    if c_base != 0 {
        return Err(format!(
            "live baseline register failed ({c_base}): {o_base} {e_base}"
        ));
    }

    let (c1, o1, e1) = register_call(
        root,
        fdcare_bin,
        &fx.live_primary_template,
        &fx.question,
        "dist_primary.json",
    )?;
    if c1 != 0 {
        return Err(format!("live primary register #1 failed ({c1}): {o1} {e1}"));
    }
    let (c2, o2, e2) = register_call(
        root,
        fdcare_bin,
        &fx.live_primary_template,
        &fx.question,
        "dist_primary.json",
    )?;
    if c2 != 0 {
        return Err(format!("live primary register #2 failed ({c2}): {o2} {e2}"));
    }

    let byte_identical = o1 == o2;
    let verify = VerifyOptions {
        require_certificate: true,
        ..Default::default()
    };
    let registered = Envelope::decode_and_verify(o1.trim(), &verify).map_err(err)?;
    let retry = Envelope::decode_and_verify(o2.trim(), &verify).map_err(err)?;
    let reg1 = registered
        .data()
        .get("registration")
        .and_then(Field::as_object)
        .ok_or("missing data.registration in #1")?;
    let reg2 = retry
        .data()
        .get("registration")
        .and_then(Field::as_object)
        .ok_or("missing data.registration in #2")?;

    let same_id =
        reg1.get("forecast_id") == reg2.get("forecast_id") && reg1.get("forecast_id").is_some();
    let same_digest = reg1.get("record_digest") == reg2.get("record_digest")
        && reg1.get("record_digest").is_some();
    let eligible = reg1
        .get("eligible_at_registration")
        .and_then(Field::as_bool)
        == Some(true);

    // Live registrations ignore the fixture epoch. A read at that epoch would
    // predate the committed primary and must fail the evidence-time guard.
    let id = reg1
        .get("forecast_id")
        .and_then(Field::as_str)
        .ok_or("missing forecast ID")?;
    let time = reg1
        .get("registered_at_us")
        .and_then(Field::as_str)
        .ok_or("missing registration time")?
        .parse::<i64>()
        .map_err(err)?;
    let at = registered
        .anchor()
        .as_of
        .as_deref()
        .ok_or("missing registration clock")?;
    if parse_dc_instant_rfc3339(at, "registration")
        .map_err(err)?
        .as_micros()
        != time
    {
        return Err("registration anchor differs from committed time".into());
    }
    let cmd = &registered
        .next_actions()
        .first()
        .ok_or("missing score action")?
        .command;
    if cmd.program != "fdcare"
        || cmd.verb != "forecast score"
        || cmd.argv != [id, "--world", WORLD, "--json"]
    {
        return Err("unexpected primary score command".into());
    }
    let args: Vec<_> = cmd
        .verb
        .split_whitespace()
        .chain(cmd.argv.iter().map(String::as_str))
        .collect();
    let (exit, stdout, stderr) = invoke_fdcare(root, fdcare_bin, &args, None)?;
    let score = Envelope::decode_and_verify(stdout.trim(), &verify).map_err(err)?;
    if exit != 4
        || score.verb() != "forecast score"
        || !score.claims().is_empty()
        || score.data().get("score_status").and_then(Field::as_str) != Some("pending")
        || score.data().get("forecast_id").and_then(Field::as_str) != Some(id)
    {
        return Err(format!(
            "unexpected primary score ({exit}): {stdout} {stderr}"
        ));
    }
    let (cl, ol, el) = invoke_fdcare(root, fdcare_bin, &["forecast", "ledger"], None)?;
    if cl != 0 {
        return Err(format!("forecast ledger read failed ({cl}): {ol} {el}"));
    }
    let ledger = Envelope::decode_and_verify(ol.trim(), &verify).map_err(err)?;
    if ledger.anchor().heads != score.anchor().heads {
        return Err("the score and ledger reads disagree on the committed heads".into());
    }
    let ledger_count = ledger
        .data()
        .get("registrations")
        .and_then(Field::as_array)
        .ok_or("missing ledger registrations")?
        .len();

    let baseline = Envelope::decode_and_verify(o_base.trim(), &verify).map_err(err)?;
    let baseline_id = baseline
        .data()
        .get("registration")
        .and_then(Field::as_object)
        .and_then(|r| r.get("forecast_id"))
        .and_then(Field::as_str)
        .ok_or("missing baseline ID")?;
    let cutoff = reg1
        .get("cutoff_us")
        .and_then(Field::as_str)
        .ok_or("missing primary cutoff")?
        .parse::<i64>()
        .map_err(err)?;
    let due_count = check_due_handoff(root, fdcare_bin, &ledger, [baseline_id, id], cutoff)?;
    let after = (cutoff / 1_000_000 + 1).to_string();
    fs::write(root.join(DIR).join("after-cutoff.txt"), after).map_err(err)?;
    let ok =
        byte_identical && same_id && same_digest && eligible && ledger_count == 3 && due_count == 2;
    let summary = format!(
        "{{\"ok\":{ok},\"phase\":\"live-idempotent\",\"byte_identical\":{byte_identical},\"same_forecast_id\":{same_id},\"same_record_digest\":{same_digest},\"eligible\":{eligible},\"ledger_entries\":{ledger_count},\"score_exit\":{exit},\"triage_due_count\":{due_count}}}\n"
    );
    Ok((if ok { 0 } else { 8 }, summary, String::new()))
}

fn gym_source(triage: &Envelope) -> Result<&JsonObject, String> {
    triage
        .data()
        .get("next_actions")
        .and_then(Field::as_array)
        .and_then(|tiers| tiers.last())
        .and_then(Field::as_object)
        .and_then(|tier| tier.get("sources"))
        .and_then(Field::as_array)
        .and_then(|sources| sources.first())
        .and_then(Field::as_object)
        .filter(|source| source.get("id").and_then(Field::as_str) == Some("due_forecasts"))
        .ok_or_else(|| "missing due_forecasts source in gym triage".to_owned())
}

/// The historical slot is resolved. The admitted baseline and primary
/// share a whole-second cutoff. Follow the actual triage command a second later.
fn check_due_handoff(
    root: &Path,
    fdcare_bin: &Path,
    ledger: &Envelope,
    expected: [&str; 2],
    cutoff_us: i64,
) -> Result<usize, String> {
    let read = |args: &[&str], epoch: Option<&str>, exit: i32| {
        let (code, out, _) = invoke_fdcare(root, fdcare_bin, args, epoch)?;
        if code != exit {
            return Err(format!(
                "forecast orientation read returned {code}, expected {exit}"
            ));
        }
        Envelope::decode_and_verify(
            out.trim(),
            &VerifyOptions {
                require_certificate: true,
                ..VerifyOptions::default()
            },
        )
        .map_err(err)
    };
    let gym = ["triage", "--focus", "gym"];
    let early = read(&gym, FRESH_EPOCH, 4)?;
    let blocked = gym_source(&early)?;
    if blocked.get("state").and_then(Field::as_str) != Some("unavailable")
        || blocked.get("items_count").and_then(Field::as_str) != Some("0")
        || !blocked
            .get("reason")
            .and_then(Field::as_str)
            .is_some_and(|r| r.contains("FDCARE-REF-248"))
        || expected
            .iter()
            .any(|id| early.to_canonical_json().contains(*id))
        || early
            .next_actions()
            .iter()
            .any(|a| a.command.verb.starts_with("forecast "))
    {
        return Err("triage did not withhold the premature forecast snapshot".into());
    }
    let [baseline_id, primary_id] = expected;
    if cutoff_us % 1_000_000 != 0 || baseline_id == primary_id {
        return Err("expected two separate registrations with a whole-second cutoff".into());
    }
    let cutoff = cutoff_us / 1_000_000;
    let epoch = cutoff.to_string();
    let later = (cutoff + 1).to_string();
    let triage = read(&gym, Some(&epoch), 4)?;
    let live = gym_source(&triage)?;
    if live.get("state").and_then(Field::as_str) != Some("live")
        || live.get("items_count").and_then(Field::as_str) != Some("2")
        || !expected.iter().all(|id| {
            triage.next_actions().iter().any(|a| {
                a.command.verb == "forecast score"
                    && a.command.argv.first().map(String::as_str) == Some(*id)
            })
        })
    {
        return Err("gym triage did not rank both unresolved slots at their cutoff".into());
    }
    let cmd = triage
        .next_actions()
        .iter()
        .map(|a| &a.command)
        .find(|cmd| cmd.verb == "forecast due")
        .ok_or("no forecast due link from triage")?;
    if cmd.program != "fdcare"
        || !cmd.argv.iter().any(|a| a == "--json")
        || !cmd.argv.windows(2).any(|p| p == ["--world", WORLD])
        || !cmd.argv.iter().any(|a| a == "--cursor")
    {
        return Err("incomplete forecast queue command".into());
    }
    let args: Vec<_> = cmd
        .verb
        .split_whitespace()
        .chain(cmd.argv.iter().map(String::as_str))
        .collect();
    let due = read(&args, Some(&later), 0)?;
    let at = due
        .anchor()
        .as_of
        .as_deref()
        .ok_or("missing queue observation time")?;
    let rows = due
        .data()
        .get("registrations")
        .and_then(Field::as_array)
        .ok_or("missing linked registrations")?;
    if due.verb() != "forecast due"
        || due.anchor().heads != ledger.anchor().heads
        || parse_dc_instant_rfc3339(at, "due")
            .map_err(err)?
            .as_micros()
            != cutoff_us
        || triage
            .data()
            .get("context")
            .and_then(Field::as_object)
            .and_then(|o| o.get("forecast_as_of"))
            .and_then(Field::as_str)
            != Some(at)
        || !expected.iter().all(|id| {
            rows.iter().any(|row| {
                row.as_object()
                    .and_then(|o| o.get("forecast_id"))
                    .and_then(Field::as_str)
                    == Some(*id)
            })
        })
    {
        return Err("triage and the authenticated forecast due queue disagree".into());
    }
    Ok(rows.len())
}

fn run_key_show_and_audit(root: &Path, fdcare_bin: &Path) -> Result<(i32, String, String), String> {
    let dir = root.join(DIR);
    let (c_tdk, o_tdk, e_tdk) =
        invoke_fdcare(root, fdcare_bin, &["key", "show", "TDK-0001"], FRESH_EPOCH)?;
    if c_tdk != 0 {
        return Err(format!("key show TDK-0001 failed ({c_tdk}): {o_tdk} {e_tdk}"));
    }
    let v_tdk = parse_json(o_tdk.trim()).map_err(|e| e.to_string())?;
    let tdk_kind = v_tdk
        .as_object()
        .and_then(|o| o.get("data"))
        .and_then(JsonValue::as_object)
        .and_then(|o| o.get("key"))
        .and_then(JsonValue::as_object)
        .and_then(|o| o.get("key_space"))
        .and_then(JsonValue::as_str)
        .unwrap_or("");

    let (c_tpk, o_tpk, e_tpk) =
        invoke_fdcare(root, fdcare_bin, &["key", "show", "TPK-0001"], FRESH_EPOCH)?;
    if c_tpk != 0 || !o_tpk.contains("\"key_space\":\"TenantPartyKey\"") {
        return Err(format!(
            "key show TPK-0001 answered ({c_tpk}): {o_tpk} {e_tpk}"
        ));
    }

    let sealed_wdk_id = "WDK-SEALER-PROBE-999";
    let (c_wdk, o_wdk, e_wdk) =
        invoke_fdcare(root, fdcare_bin, &["key", "show", sealed_wdk_id], FRESH_EPOCH)?;
    let v_wdk = parse_json(o_wdk.trim()).map_err(|e| e.to_string())?;
    let wdk_code = v_wdk
        .as_object()
        .and_then(|o| o.get("refusal"))
        .and_then(JsonValue::as_object)
        .and_then(|o| o.get("code"))
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    let zero_echo = !o_wdk.contains(sealed_wdk_id) && !e_wdk.contains(sealed_wdk_id);

    let baseline_tape = fs::read_to_string(dir.join("tape_digest.txt")).map_err(err)?;
    let current_tape = tape_cell_digest(&dir)?;
    let tape_unchanged = baseline_tape.trim() == current_tape;

    let ok = tdk_kind == "TenantDecedentKey"
        && c_wdk == 3
        && wdk_code == "FDCARE-REF-246"
        && zero_echo
        && tape_unchanged;
    let out = format!(
        "{{\"ok\":{ok},\"phase\":\"key-show-and-audit\",\"tdk_kind\":\"{tdk_kind}\",\"wdk_exit\":{c_wdk},\"wdk_code\":\"{wdk_code}\",\"zero_echo\":{zero_echo},\"tape_unchanged\":{tape_unchanged}}}\n"
    );
    Ok((if ok { 0 } else { 8 }, out, String::new()))
}

/// The seed has two authors on one lane, with one resolved baseline, one open baseline and one open
/// forecast. Each filter must keep exactly its own rows of the unfiltered queue.
fn run_queue_filters(root: &Path, fdcare_bin: &Path) -> Result<(i32, String, String), String> {
    let verify = VerifyOptions {
        require_certificate: true,
        ..VerifyOptions::default()
    };
    let read = |args: &[&str], epoch: Option<&str>| {
        let (exit, out, stderr) = invoke_fdcare(root, fdcare_bin, args, epoch)?;
        if exit != 0 {
            return Err(format!("{args:?} left with {exit}: {out} {stderr}"));
        }
        Envelope::decode_and_verify(out.trim(), &verify).map_err(err)
    };
    // Registration IDs and author kinds, in the order of the reply.
    let rows = |page: &Envelope| -> Result<Vec<(String, String)>, String> {
        page.data()
            .get("registrations")
            .and_then(Field::as_array)
            .ok_or("missing registrations")?
            .iter()
            .map(|row| {
                let field = |key: &str| {
                    row.as_object()
                        .and_then(|row| row.get(key))
                        .and_then(Field::as_str)
                        .map(str::to_owned)
                };
                field("forecast_id")
                    .zip(field("author_kind"))
                    .ok_or_else(|| "incomplete registration".to_owned())
            })
            .collect()
    };
    let of = |all: &[(String, String)], kind: &str| -> Vec<(String, String)> {
        all.iter().filter(|row| row.1 == kind).cloned().collect()
    };
    let (baseline, agent) = ("baseline:seasonal-naive", "agent:sim-forecaster");

    let all = rows(&read(&["forecast", "ledger"], None)?)?;
    let baselines = rows(&read(&["forecast", "ledger", "--author", baseline], None)?)?;
    let agents = rows(&read(&["forecast", "ledger", "--author", agent], None)?)?;

    // Past the shared cutoff both open slots are due and the resolved one is not.
    let epoch = fs::read_to_string(root.join(DIR).join("after-cutoff.txt")).map_err(err)?;
    let due = rows(&read(&["forecast", "due"], Some(&epoch))?)?;
    let due_agent = rows(&read(
        &["forecast", "due", "--author", agent],
        Some(&epoch),
    )?)?;

    let ok = all.len() == 3
        && baselines.len() == 2
        && agents.len() == 1
        && baselines == of(&all, "baseline")
        && agents == of(&all, "agent")
        && due.len() == 2
        && due_agent == agents
        && due.iter().all(|row| all.contains(row));
    let out = format!(
        "{{\"ok\":{ok},\"phase\":\"queue-filters\",\"ledger\":{},\"by_baseline\":{},\"by_agent\":{},\"due\":{},\"due_by_agent\":{}}}\n",
        all.len(),
        baselines.len(),
        agents.len(),
        due.len(),
        due_agent.len()
    );
    Ok((if ok { 0 } else { 8 }, out, String::new()))
}

// A different world or observation can have all the same rows. Compare the full
// cut as well as the contents, even when the difference is just one second.
fn same_selection(lanes: &Envelope, direct: &Envelope, linked: &Envelope) -> bool {
    [direct, linked].iter().all(|page| {
        page.world() == lanes.world() && page.anchor() == lanes.anchor() && page.exit() == 0
    }) && linked.verb() == direct.verb()
        && linked.data() == direct.data()
}

fn coverage_page(
    root: &Path,
    fdcare_bin: &Path,
    args: &[&str],
    when: i64,
    exit: i32,
) -> Result<Envelope, String> {
    let (code, out, stderr) = invoke_fdcare(root, fdcare_bin, args, Some(&when.to_string()))?;
    if code != exit || !stderr.is_empty() {
        return Err(format!(
            "forecast coverage read exited {code}, expected {exit} and quiet stderr"
        ));
    }
    let page = Envelope::decode_and_verify(
        out.trim(),
        &VerifyOptions {
            require_certificate: true,
            ..Default::default()
        },
    )
    .map_err(err)?;
    if i32::from(page.exit()) != exit
        || out != format!("{}\n", page.to_canonical_json())
        || !page
            .page()
            .and_then(|p| p.list.as_ref())
            .is_some_and(|p| !p.truncated && p.next_cursor.is_none())
    {
        return Err("expected a complete canonical forecast page and matching exit".into());
    }
    Ok(page)
}

fn observed_at(page: &Envelope, seconds: i64) -> Result<&str, String> {
    let as_of = page
        .anchor()
        .as_of
        .as_deref()
        .ok_or("missing forecast observation")?;
    let micros = parse_dc_instant_rfc3339(as_of, "forecast")
        .map_err(err)?
        .as_micros();
    if seconds.checked_mul(1_000_000) != Some(micros) {
        return Err(format!("{} answered at the wrong instant", page.verb()));
    }
    Ok(as_of)
}

/// The registrations are real writes. Their times change the forecast head,
/// certificates and cursors on every fresh store. Check those bytes within the
/// store, then report the entire lane data and the results of both commands.
fn run_lanes(root: &Path, fdcare_bin: &Path) -> Result<(i32, String, String), String> {
    let epoch = fs::read_to_string(root.join(DIR).join("after-cutoff.txt")).map_err(err)?;
    let at = epoch.parse::<i64>().map_err(err)?;
    let args = ["forecast", "lanes", "--world", WORLD];
    let lanes = coverage_page(root, fdcare_bin, &args, at, 4)?;
    let as_of = observed_at(&lanes, at)?;
    if lanes.verb() != "forecast lanes"
        || !lanes.world().is_some_and(|w| {
            w.kind == WorldKind::Sim
                && WORLD.strip_prefix("sim:") == Some(w.instance.as_str())
                && w.tenant.as_deref() == Some(TENANT)
        })
        || lanes.anchor().heads.is_empty()
    {
        return Err("forecast lanes lost its verb, world or heads".into());
    }
    let [Field::Object(lane)] = lanes
        .data()
        .get("lanes")
        .and_then(Field::as_array)
        .ok_or("missing forecast lanes")?
    else {
        return Err("expected one WONDER forecast lane".into());
    };
    let mut result = JsonObject::new();
    result.insert("verb", Field::Str(lanes.verb().to_owned()));
    result.insert("data", Field::Object(lanes.data().clone()));
    result.insert("as_of", Field::Str(as_of.to_owned()));
    for (name, count, field) in [
        ("ledger", "registration_count", "linked_ledger"),
        ("due", "due_count", "linked_due"),
    ] {
        let n = linked_count(root, fdcare_bin, &lanes, lane, name, at)?;
        if lane
            .get(count)
            .and_then(Field::as_str)
            .and_then(|s| s.parse::<usize>().ok())
            != Some(n)
        {
            return Err(format!(
                "forecast {name} count disagrees with lane coverage"
            ));
        }
        result.insert(field, Field::Int(i64::try_from(n).map_err(err)?));
    }
    let repeated = coverage_page(root, fdcare_bin, &args, at, 4)?;
    if repeated.to_canonical_json() != lanes.to_canonical_json() {
        return Err("lane response changed while following the queue links".into());
    }
    Ok((
        i32::from(lanes.exit()),
        format!("{}\n", Field::Object(result).to_canonical_json()),
        String::new(),
    ))
}

fn linked_count(
    root: &Path,
    fdcare_bin: &Path,
    lanes: &Envelope,
    lane: &JsonObject,
    name: &str,
    at: i64,
) -> Result<usize, String> {
    let later = at.checked_add(1).ok_or("invalid forecast cutoff")?;
    let handle = lane
        .get("lane_handle")
        .and_then(Field::as_str)
        .ok_or("missing lane handle")?;
    let verb = format!("forecast {name}");
    let command = lanes
        .next_actions()
        .iter()
        .map(|a| &a.command)
        .find(|c| c.verb == verb)
        .ok_or_else(|| format!("missing {verb} command"))?;
    let flag = |key: &str| {
        command.argv.windows(2).find_map(|pair| match pair {
            [flag, value] if flag == key => Some(value.as_str()),
            _ => None,
        })
    };
    let cursor = flag("--cursor").ok_or_else(|| format!("missing {verb} cursor"))?;
    if command.program != "fdcare"
        || flag("--world") != Some(WORLD)
        || flag("--lane") != Some(handle)
        || !command.argv.iter().any(|a| a == "--json")
    {
        return Err(format!("{verb} command lost the displayed lane or world"));
    }
    let argv: Vec<_> = command
        .verb
        .split_whitespace()
        .chain(command.argv.iter().map(String::as_str))
        .collect();
    let direct = coverage_page(root, fdcare_bin, &["forecast", name], at, 0)?;
    let linked = coverage_page(root, fdcare_bin, &argv, later, 0)?;
    if direct.verb() != verb
        || !same_selection(lanes, &direct, &linked)
        || linked
            .page()
            .and_then(|p| p.list.as_ref())
            .and_then(|p| p.cursor.as_deref())
            != Some(cursor)
    {
        return Err(format!(
            "linked {verb} disagrees with the original lane selection"
        ));
    }
    let rows = linked
        .data()
        .get("registrations")
        .and_then(Field::as_array)
        .ok_or_else(|| format!("missing {verb} registrations"))?;
    if rows
        .iter()
        .any(|row| row.as_object().and_then(|r| r.get("lane")) != lane.get("lane"))
    {
        return Err(format!("{verb} rows disagree with lane coverage"));
    }
    // A fresh unbound read one second later has identical data but must
    // fail the very comparison used for the cursor-bound read.
    let fresh = coverage_page(root, fdcare_bin, &["forecast", name], later, 0)?;
    observed_at(&fresh, later)?;
    if fresh.data() != linked.data()
        || fresh.anchor().heads != lanes.anchor().heads
        || fresh.world() != lanes.world()
        || fresh.verb() != verb
        || fresh.anchor().freshness != lanes.anchor().freshness
        || same_selection(lanes, &direct, &fresh)
    {
        return Err(format!("{verb} did not distinguish the later observation"));
    }
    Ok(rows.len())
}

/// CLI entrypoint for `xtask forecast-register-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-tmp/forecast-register"));
    let fdcare_bin = std::env::var_os("FDCARE_BIN")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from);
    execute_in_sandbox(args, &world_dir, repo_root, fdcare_bin.as_deref())
}

/// Sandbox entrypoint invoked by `xtask e2e` (`e2e:forecast-register`).
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    sandbox_root: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let Some(phase) = args.first().map(String::as_str) else {
        return (2, String::new(), USAGE.to_owned());
    };
    if args.len() > 1 {
        return (2, String::new(), USAGE.to_owned());
    }
    let dir = sandbox_root.join(DIR);
    if phase == "seed" {
        let lab = match crate::m0_reads::lab_binary(repo_root) {
            Ok(b) => b,
            Err(e) => return (5, String::new(), format!("resolve fdcare-lab: {e}\n")),
        };
        let out = match Command::new(lab)
            .env_clear()
            .arg("--forecast-register-seed")
            .arg(&dir)
            .output()
        {
            Ok(o) => o,
            Err(e) => return (5, String::new(), format!("spawn fdcare-lab: {e}\n")),
        };
        let code = out.status.code().unwrap_or(5);
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        if code == 0 {
            let d = match tape_cell_digest(&dir) {
                Ok(d) => d,
                Err(e) => return (5, String::new(), format!("hash CELL-TAPE after seed: {e}\n")),
            };
            if let Err(e) = fs::write(dir.join("tape_digest.txt"), format!("{d}\n")) {
                return (5, String::new(), format!("write tape_digest.txt: {e}\n"));
            }
        }
        return (code, stdout, stderr);
    }

    let Some(bin) = fdcare_bin else {
        return (
            5,
            String::new(),
            "FDCARE_BIN is required for forecast-register-fixture phases\n".to_owned(),
        );
    };
    let fx = match load_fixtures(&dir) {
        Ok(f) => f,
        Err(e) => return (5, String::new(), format!("{e}\n")),
    };

    let res = match phase {
        "hist-retry-1" | "hist-retry-2" => register_call(
            sandbox_root,
            bin,
            &fx.old_template,
            &fx.question,
            "dist_ok.json",
        ),
        "late-221" => register_call(
            sandbox_root,
            bin,
            &fx.late_template,
            &fx.question,
            "dist_ok.json",
        ),
        "no-baseline-222" => register_call(
            sandbox_root,
            bin,
            &fx.live_primary_template,
            &fx.question,
            "dist_primary.json",
        ),
        "low-mass-228" => register_call(
            sandbox_root,
            bin,
            &fx.live_primary_template,
            &fx.question,
            "dist_low_mass.json",
        ),
        "live-idempotent" => run_live_idempotent(sandbox_root, bin, &fx),
        "pooled-score-226" => invoke_fdcare(
            sandbox_root,
            bin,
            &[
                "forecast",
                "score",
                fx.resolved_forecast_id.as_str(),
                "--lane",
                "statcan-13-10-0768",
            ],
            FRESH_EPOCH,
        ),
        "score-fresh" => invoke_fdcare(
            sandbox_root,
            bin,
            &["forecast", "score", fx.resolved_forecast_id.as_str()],
            FRESH_EPOCH,
        ),
        "tape-show-live" => invoke_fdcare(
            sandbox_root,
            bin,
            &["tape", "show", "--source", "cdc-wonder-1.02"],
            FRESH_EPOCH,
        ),
        "tape-status-stale" => invoke_fdcare(
            sandbox_root,
            bin,
            &["tape", "status", "--source", "cdc-wonder-1.02"],
            STALE_EPOCH,
        ),
        "score-stale-234" => invoke_fdcare(
            sandbox_root,
            bin,
            &["forecast", "score", fx.resolved_forecast_id.as_str()],
            STALE_EPOCH,
        ),
        // Only the operator can provision what this command reads, so whoever runs the harness is
        // refused: root and other platforms at once, an ordinary Linux user for owning the store.
        "resolve-refused-318" => invoke_fdcare(
            sandbox_root,
            bin,
            &["forecast", "resolve", fx.resolved_forecast_id.as_str()],
            None,
        ),
        "queue-filters" => run_queue_filters(sandbox_root, bin),
        "lanes" => run_lanes(sandbox_root, bin),
        "key-show-and-audit" => run_key_show_and_audit(sandbox_root, bin),
        // `e2e:kpi-register` freezes a batch and registers it in this store.
        "kpi-vector" => crate::sci::kpi::live(sandbox_root, &dir.join("ledger"), |argv| {
            invoke_fdcare(sandbox_root, bin, argv, FRESH_EPOCH)
        }),
        other => {
            return (
                2,
                String::new(),
                format!("FDCARE-REF-346: unknown phase '{other}'\n{USAGE}"),
            );
        }
    };
    match res {
        Ok(triple) => triple,
        Err(e) => (5, String::new(), format!("{e}\n")),
    }
}

fn expect_paths(base: Expect, checks: &[(&str, JsonValue)]) -> Expect {
    checks.iter().fold(base, |acc, (ptr, val)| {
        acc.with_json_path(ptr, val.clone())
            .expect("valid json pointer")
    })
}

/// Build the registered `e2e:forecast-register` script (`BD-061`).
#[must_use]
pub fn e2e_script() -> Script {
    let step = |name: &str, phase: &str, expect: Expect| {
        Step::new(
            name,
            vec![
                "xtask".to_owned(),
                "forecast-register-fixture".to_owned(),
                phase.to_owned(),
            ],
            expect,
        )
    };
    let s = |v: &str| JsonValue::str(v);
    let t = JsonValue::Bool(true);

    Script {
        name: "forecast-register".to_owned(),
        description: "BD-061 forecast register|score|ledger, tape show|status, and key show end-to-end: idempotent per slot, 221 late, 222 missing baseline, 228 below min_mass, 226 pooled scoring, tape show/status read-only + stale exit 4 + 234 stale scoring, and key show / 246 sealed refusal".to_owned(),
        world_id: "sim-forecast-register-001".to_owned(),
        seed: 61,
        steps: vec![
            step(
                "forecast-register-seed",
                "seed",
                expect_paths(Expect::ok(), &[("/ok", t.clone()), ("/tape_entries", JsonValue::Int(7))]),
            ),
            step(
                "forecast-register-historical-retry-1",
                "hist-retry-1",
                expect_paths(
                    Expect::ok(),
                    &[("/verb", s("forecast register")), ("/data/registration/registered", t.clone())],
                ),
            ),
            step(
                "forecast-register-historical-retry-2",
                "hist-retry-2",
                expect_paths(
                    Expect::ok(),
                    &[("/verb", s("forecast register")), ("/data/registration/registered", t.clone())],
                ),
            ),
            step(
                "forecast-register-late-221",
                "late-221",
                expect_paths(
                    Expect::ok().with_exit(3).with_refusal(RefusalCode::from_u16(221)),
                    &[("/refusal/code", s("FDCARE-REF-221"))],
                ),
            ),
            step(
                "forecast-register-no-baseline-222",
                "no-baseline-222",
                expect_paths(
                    Expect::ok().with_exit(3).with_refusal(RefusalCode::from_u16(222)),
                    &[("/refusal/code", s("FDCARE-REF-222"))],
                ),
            ),
            step(
                "forecast-register-below-min-mass-228",
                "low-mass-228",
                expect_paths(
                    Expect::ok().with_exit(3).with_refusal(RefusalCode::from_u16(228)),
                    &[("/refusal/code", s("FDCARE-REF-228"))],
                ),
            ),
            step(
                "forecast-register-pooled-score-226",
                "pooled-score-226",
                expect_paths(
                    Expect::ok().with_exit(3).with_refusal(RefusalCode::from_u16(226)),
                    &[("/refusal/code", s("FDCARE-REF-226"))],
                ),
            ),
            step(
                "forecast-register-score-fresh-ok",
                "score-fresh",
                expect_paths(
                    Expect::ok(),
                    &[("/verb", s("forecast score")), ("/data/score_status", s("scored"))],
                ),
            ),
            step(
                "forecast-register-tape-show-live",
                "tape-show-live",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/verb", s("tape show")),
                        ("/data/lanes/0/state", s("Live")),
                        ("/data/captures/0/vintage", s("2026-W01-wonder-provisional-residence")),
                    ],
                ),
            ),
            step(
                "forecast-register-tape-status-stale-4",
                "tape-status-stale",
                expect_paths(
                    Expect::ok().with_exit(4),
                    &[("/verb", s("tape status")), ("/data/lanes/0/state", s("Stale"))],
                ),
            ),
            step(
                "forecast-register-score-stale-234",
                "score-stale-234",
                expect_paths(
                    Expect::ok().with_exit(6).with_refusal(RefusalCode::from_u16(234)),
                    &[("/refusal/code", s("FDCARE-REF-234"))],
                ),
            ),
            step(
                "forecast-register-resolve-refused-318",
                "resolve-refused-318",
                expect_paths(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(318)),
                    &[("/verb", s("forecast resolve")), ("/refusal/code", s("FDCARE-REF-318"))],
                ),
            ),
            step(
                "forecast-register-live-idempotent",
                "live-idempotent",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/ok", t.clone()),
                        ("/byte_identical", t.clone()),
                        ("/same_forecast_id", t.clone()),
                        ("/same_record_digest", t.clone()),
                        ("/score_exit", JsonValue::Int(4)),
                        ("/ledger_entries", JsonValue::Int(3)),
                        ("/triage_due_count", JsonValue::Int(2)),
                    ],
                ),
            ),
            step(
                "forecast-register-queue-filters",
                "queue-filters",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/ok", t.clone()),
                        ("/ledger", JsonValue::Int(3)),
                        ("/by_baseline", JsonValue::Int(2)),
                        ("/by_agent", JsonValue::Int(1)),
                        ("/due", JsonValue::Int(2)),
                        ("/due_by_agent", JsonValue::Int(1)),
                    ],
                ),
            ),
            step(
                "forecast-register-lanes",
                "lanes",
                expect_paths(
                    Expect::ok().with_exit(4),
                    &[
                        ("/verb", s("forecast lanes")),
                        ("/as_of", s("2099-01-01T00:00:01Z")),
                        ("/data/lanes/0/lane", s("wonder-provisional-residence")),
                        ("/data/lanes/0/registration_count", s("3")),
                        ("/data/lanes/0/unresolved_count", s("2")),
                        ("/data/lanes/0/due_count", s("2")),
                        ("/data/lanes/0/source_state", s("Stale")),
                        ("/linked_ledger", JsonValue::Int(3)),
                        ("/linked_due", JsonValue::Int(2)),
                    ],
                ),
            ),
            step(
                "forecast-register-key-show-and-audit",
                "key-show-and-audit",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/ok", t.clone()),
                        ("/tdk_kind", s("TenantDecedentKey")),
                        ("/wdk_code", s("FDCARE-REF-246")),
                        ("/zero_echo", t.clone()),
                        ("/tape_unchanged", t),
                    ],
                ),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}
