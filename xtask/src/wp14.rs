//! Composed WP-14 M0 end-to-end execution driver (`fdc-program-upi.1.92`, `e2e:wp-14-m0`,
//! plan §16, §26.6, §27.4, §12.4–§12.6, §41.1).
//!
//! Drives the real landed crates together with real on-disk handoff artifacts inside the
//! isolated `xtask e2e` Sim sandbox (`FDCARE_WORLD_DIR`), with zero mocks and zero fake
//! fixtures standing in for live results:
//! - **BD-052 (`fdcare-sealer` binary, out-of-process per `INV-P1`):** invokes the compiled
//!   `fdcare-sealer decedent-gen` binary to emit canonical ids-only `FMT-SYNDEC-BATCH-1` /
//!   `FMT-SYNDEC-1` synthetic decedents (L-03 Philox4x32-10), verifies zero PII (`215` on
//!   planted name) and Real-lane closure (`325` on real world).
//! - **BD-051 (`fdcare-world::ops`):** consumes the live synthetic decedent batch from disk,
//!   schedules those synthetic cases on the retort and trade kernels, verifies every
//!   `GATE-OPS-01` known answer (`KA-DC-1`, `KA-DC-30`, FS-1 cooler, Erlang-A, `KA-DC-27`,
//!   `KA-DC-28`, `KA-DC-31`, FL preneed trust arithmetic), and exercises both `152`
//!   (`CapabilityMismatch`) and `153` (`InfeasibleItinerary`) refusals.
//! - **BD-008 (`fdcare-world::authz` + `fdcare-core::acts`):** loads the live protected
//!   `registries/reserved_acts.toml` and `registries/interlocks.toml`, prepares a non-minting
//!   `ActPacketDraft` for `DispositionReleased` (`retort`) bound to the synthetic decedent's
//!   `RemainsUnitId` and `GATE-OPS-01` digest, and verifies `340` (`ReservedActByAgent`) when
//!   an agent attempts execution.
//! - **BD-031 (`fdcare-ledger`):** commits all three upstream artifacts into a real on-disk
//!   filesystem `Store` (`CellId::Custody`, `CellId::Reservation`, `CellId::Effect`) with
//!   cross-cell dependencies, closes writers, cold-reopens from disk, verifies all three
//!   chains (`verify_cell`), snapshots a dependency-closed `Anchor`, and replays twice
//!   through `CustodyProjectionKernel` and `OperationsProjectionKernel` proving bit-identical
//!   digests (`verify_replay_match`).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::acts::{AgentActionClass, AgentEffect, ReservedActRegistry};
use fdcare_core::count::{CountCell, CountLane};
use fdcare_core::ids::{
    AnchorRef, CaseId, Digest32, OccurrenceId, OriginId, RemainsUnitId, SiteId, SubjectId,
    TagDigest, TenantDecedentKey, TenantPartyKey, WorldInstance, WorldKind, WorldRef,
};
use fdcare_core::money::{FaUnitRef, Money};
use fdcare_ledger::cas::{MetadataContract, RetentionClass};
use fdcare_ledger::ledger::{
    AppendRequest, CellId, CellMacKey, CommittedHead, EPOCH_HANDOVER_LEN, EpochHandover,
    LedgerReader, LedgerRefusal, LedgerWriter, NoopTraceSink, QuarantineInfo, RecordKind,
    RecordTime, Store, WriterLease, verify_cell,
};
use fdcare_ledger::replay::{
    CustodyProjectionKernel, OperationsProjectionKernel, ReplayKernel, replay_at_anchor,
    verify_replay_match,
};
use fdcare_world::authz::{ActPacketRequest, AuthzEngine, VecAuthzTraceSink};
use fdcare_world::ops::OpsError;
use fdcare_world::ops::queues::{
    ErlangAParams, OfferedLoad, Probability, SinusoidalArrivalSpec, StayDistribution,
    compare_cooler_pooling, erlang_a, erlang_b, min_slots_for_blocking, mt_g_inf_integrated_load,
    mt_g_inf_integrated_load_quadrature, mt_g_inf_occupancy_tail, poisson_cdf,
};
use fdcare_world::ops::retort::{CremationJob, RetortConfig, solve_two_retort_hot_loading};
use fdcare_world::ops::trade::{
    FlPreneedContract, FlPreneedMerchandiseItem, TradeCapacity, TradeCase, TradeOutcome,
    TradeRoute, compare_fl_trust_paths, evaluate_trade_fifo_order, solve_trade_routing_exact,
};

/// Binary name of the out-of-process security-boundary sealer (`INV-P1`).
pub const SEALER_BIN_NAME: &str = "fdcare-sealer";

const FMT_SYNDEC_BATCH_MAGIC: [u8; 4] = *b"FDSB";
const FMT_SYNDEC_BATCH_VERSION: u16 = 1;
const FMT_SYNDEC_MAGIC: [u8; 4] = *b"FDSD";
const FMT_SYNDEC_VERSION: u16 = 1;

/// Decoded ids-only synthetic decedent transferred across the `fdcare-sealer` process boundary
/// via `FMT-SYNDEC-1` canonical S0 codecs (zero `fdcare-sealer` crate link; `INV-P1`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DecodedSyntheticDecedent {
    pub decedent_key: TenantDecedentKey,
    pub authorizing_party_key: TenantPartyKey,
    pub case_id: CaseId,
    pub primary_unit_id: RemainsUnitId,
    pub intake_tag: TagDigest,
    pub site_id: SiteId,
    pub origin_id: OriginId,
    pub occurrence_id: OccurrenceId,
    pub record_anchor: AnchorRef,
    pub remains_unit_count: CountCell,
    pub cohort_cell_count: CountCell,
}

/// Decode a canonical `FMT-SYNDEC-BATCH-1` byte buffer emitted by `fdcare-sealer decedent-gen`.
pub fn decode_syndec_batch(input: &[u8]) -> Result<Vec<DecodedSyntheticDecedent>, String> {
    if input.len() < 10 || input[0..4] != FMT_SYNDEC_BATCH_MAGIC {
        return Err("invalid FMT-SYNDEC-BATCH-1 magic (expected FDSB)".to_owned());
    }
    let ver = u16::from_le_bytes([input[4], input[5]]);
    if ver != FMT_SYNDEC_BATCH_VERSION {
        return Err(format!("unsupported FMT-SYNDEC-BATCH-1 version {ver}"));
    }
    let count = u32::from_le_bytes([input[6], input[7], input[8], input[9]]) as usize;
    if count == 0 || count > 10_000 {
        return Err(format!("invalid FMT-SYNDEC-BATCH-1 count {count}"));
    }
    let mut rest = &input[10..];
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        if rest.len() < 4 {
            return Err(format!("truncated record length at index {idx}"));
        }
        let rec_len = u32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
        rest = &rest[4..];
        if rest.len() < rec_len {
            return Err(format!(
                "truncated FMT-SYNDEC-1 record payload at index {idx}"
            ));
        }
        let rec = decode_syndec_record(&rest[..rec_len])?;
        out.push(rec);
        rest = &rest[rec_len..];
    }
    if !rest.is_empty() {
        return Err(format!(
            "{} unexpected trailing byte(s) in FMT-SYNDEC-BATCH-1",
            rest.len()
        ));
    }
    Ok(out)
}

fn decode_syndec_record(input: &[u8]) -> Result<DecodedSyntheticDecedent, String> {
    if input.len() < 6 || input[0..4] != FMT_SYNDEC_MAGIC {
        return Err("invalid FMT-SYNDEC-1 magic (expected FDSD)".to_owned());
    }
    let ver = u16::from_le_bytes([input[4], input[5]]);
    if ver != FMT_SYNDEC_VERSION {
        return Err(format!("unsupported FMT-SYNDEC-1 version {ver}"));
    }
    let rest = &input[6..];
    let map_id = |e: fdcare_core::ids::IdError| format!("FMT-SYNDEC-1 id decode error: {e}");
    let (decedent_key, rest) = TenantDecedentKey::decode_canonical(rest).map_err(map_id)?;
    let (authorizing_party_key, rest) = TenantPartyKey::decode_canonical(rest).map_err(map_id)?;
    let (case_id, rest) = CaseId::decode_canonical(rest).map_err(map_id)?;
    let (primary_unit_id, rest) = RemainsUnitId::decode_canonical(rest).map_err(map_id)?;
    let (intake_tag, rest) = TagDigest::decode_canonical(rest).map_err(map_id)?;
    let (site_id, rest) = SiteId::decode_canonical(rest).map_err(map_id)?;
    let (origin_id, rest) = OriginId::decode_canonical(rest).map_err(map_id)?;
    let (occurrence_id, rest) = OccurrenceId::decode_canonical(rest).map_err(map_id)?;
    let (record_anchor, rest) = AnchorRef::decode_canonical(rest).map_err(map_id)?;
    let (remains_unit_count, rest) = CountCell::decode_canonical_for_lane(rest, CountLane::General)
        .map_err(|e| format!("remains_unit_count decode error: {e}"))?;
    let (cohort_cell_count, rest) = CountCell::decode_canonical_for_lane(rest, CountLane::Wonder)
        .map_err(|e| format!("cohort_cell_count decode error: {e}"))?;
    cohort_cell_count
        .validate_wonder_release()
        .map_err(|e| format!("cohort_cell_count WONDER violation: {e}"))?;
    if !rest.is_empty() {
        return Err(format!("{} trailing byte(s) in FMT-SYNDEC-1", rest.len()));
    }
    Ok(DecodedSyntheticDecedent {
        decedent_key,
        authorizing_party_key,
        case_id,
        primary_unit_id,
        intake_tag,
        site_id,
        origin_id,
        occurrence_id,
        record_anchor,
        remains_unit_count,
        cohort_cell_count,
    })
}

/// Resolve or build the compiled out-of-process `fdcare-sealer` binary (`INV-P1`).
///
/// Mirrors `xtask::lab::resolve_or_build_fdcare_lab_bin`: checks explicit env overrides and
/// target-dir candidates first, and builds offline (`cargo build --offline --locked -j 1 -p
/// fdcare-sealer --bin fdcare-sealer`) when missing or stale relative to sealer sources.
pub fn resolve_or_build_fdcare_sealer_bin(repo_root: &Path) -> Result<PathBuf, String> {
    for key in [
        "CARGO_BIN_EXE_fdcare_sealer",
        "CARGO_BIN_EXE_fdcare-sealer",
        "FDCARE_SEALER_BIN",
    ] {
        if let Some(raw) = std::env::var_os(key) {
            let p = PathBuf::from(raw);
            if p.is_file() {
                return Ok(p);
            }
        }
    }

    let candidates = candidate_sealer_bin_paths(repo_root);
    let existing = candidates.iter().find(|p| p.is_file()).cloned();
    if let Some(ref found) = existing
        && sealer_binary_is_fresh(found, repo_root)
    {
        return Ok(found.clone());
    }

    let net_denied = std::env::var("FDCARE_E2E_NET_DENIED").as_deref() == Ok("1");
    let build_res = build_fdcare_sealer_bin(repo_root, true).or_else(|offline_err| {
        if net_denied {
            Err(offline_err)
        } else {
            build_fdcare_sealer_bin(repo_root, false)
                .map_err(|online_err| format!("{offline_err}; online retry failed: {online_err}"))
        }
    });

    match build_res {
        Ok(()) => {
            let refreshed = candidate_sealer_bin_paths(repo_root);
            refreshed
                .iter()
                .find(|p| p.is_file())
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "cargo build succeeded for `{SEALER_BIN_NAME}`, but binary was not found in {refreshed:?}"
                    )
                })
        }
        Err(build_err) => {
            if let Some(found) = existing
                && net_denied
            {
                return Ok(found);
            }
            Err(build_err)
        }
    }
}

fn inferred_target_dir_from_current_exe() -> Option<PathBuf> {
    if std::env::var_os("CARGO_TARGET_DIR").is_some() {
        return None;
    }
    let cur = std::env::current_exe().ok()?;
    for ancestor in cur.ancestors().skip(1) {
        if let Some(name) = ancestor.file_name().and_then(|s| s.to_str())
            && (name == "debug" || name == "release")
            && let Some(target_dir) = ancestor.parent()
            && (target_dir.join("CACHEDIR.TAG").is_file()
                || target_dir.join(".rustc_info.json").is_file())
        {
            return Some(target_dir.to_path_buf());
        }
    }
    None
}

/// Dedicated sub-build target directory used when compiling `fdcare-sealer` from inside a
/// running `cargo test` process so the nested `cargo build` never deadlocks on the outer
/// `cargo test`'s `.cargo-lock` in `CARGO_TARGET_DIR`.
fn sealer_subbuild_target_dir(repo_root: &Path) -> PathBuf {
    if let Some(raw) = std::env::var_os("CARGO_TARGET_DIR")
        && !raw.is_empty()
    {
        let p = PathBuf::from(raw);
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("target");
        return p.with_file_name(format!("{name}-sealer-subbuild"));
    }
    if let Some(td) = inferred_target_dir_from_current_exe() {
        let name = td.file_name().and_then(|s| s.to_str()).unwrap_or("target");
        return td.with_file_name(format!("{name}-sealer-subbuild"));
    }
    repo_root.join("target").join("wp14-sealer-subbuild")
}

fn build_fdcare_sealer_bin(repo_root: &Path, offline: bool) -> Result<(), String> {
    let subbuild_dir = sealer_subbuild_target_dir(repo_root);
    let mut cmd = Command::new("cargo");
    cmd.env_remove("CARGO_TARGET_DIR")
        .env_remove("CARGO_BUILD_TARGET_DIR")
        .arg("build");
    if offline {
        cmd.arg("--offline");
    }
    cmd.arg("--target-dir").arg(&subbuild_dir);
    cmd.args([
        "--locked",
        "-j",
        "1",
        "-p",
        "fdcare-sealer",
        "--bin",
        SEALER_BIN_NAME,
    ])
    .current_dir(repo_root);

    let out = cmd
        .output()
        .map_err(|e| format!("failed to invoke `cargo build` for `{SEALER_BIN_NAME}`: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let tail: String = stderr
            .lines()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        Err(format!(
            "`cargo build` (offline={offline}) exited with {}: {tail}",
            out.status
        ))
    }
}

fn candidate_sealer_bin_paths(repo_root: &Path) -> Vec<PathBuf> {
    let exe_name = if cfg!(windows) {
        format!("{SEALER_BIN_NAME}.exe")
    } else {
        SEALER_BIN_NAME.to_owned()
    };
    let mut out = Vec::new();

    let subbuild_dir = sealer_subbuild_target_dir(repo_root);
    out.push(subbuild_dir.join("debug").join(&exe_name));
    out.push(subbuild_dir.join("release").join(&exe_name));

    if let Ok(cur) = std::env::current_exe() {
        for ancestor in cur.ancestors().skip(1) {
            if let Some(name) = ancestor.file_name().and_then(|s| s.to_str())
                && (name == "debug" || name == "release")
            {
                out.push(ancestor.join(&exe_name));
                break;
            }
        }
        if let Some(dir) = cur.parent() {
            out.push(dir.join(&exe_name));
            if let Some(profile_dir) = dir.parent() {
                out.push(profile_dir.join(&exe_name));
            }
        }
    }

    if let Some(target_dir) = std::env::var_os("CARGO_TARGET_DIR") {
        let td = PathBuf::from(target_dir);
        out.push(td.join("debug").join(&exe_name));
        out.push(td.join("release").join(&exe_name));
    }

    out.push(repo_root.join("target").join("debug").join(&exe_name));
    out.push(repo_root.join("target").join("release").join(&exe_name));

    let mut deduped = Vec::with_capacity(out.len());
    for p in out {
        if !deduped.contains(&p) {
            deduped.push(p);
        }
    }
    deduped
}

fn sealer_binary_is_fresh(bin_path: &Path, repo_root: &Path) -> bool {
    let Ok(bin_mtime) = fs::metadata(bin_path).and_then(|m| m.modified()) else {
        return false;
    };
    let sources = [
        repo_root.join("crates/fdcare-sealer/Cargo.toml"),
        repo_root.join("crates/fdcare-sealer/src/main.rs"),
        repo_root.join("crates/fdcare-sealer/src/lib.rs"),
        repo_root.join("crates/fdcare-sealer/src/decedent_gen.rs"),
    ];
    for src in sources {
        if let Ok(src_mtime) = fs::metadata(&src).and_then(|m| m.modified())
            && src_mtime > bin_mtime
        {
            return false;
        }
    }
    true
}

// ============================================================================
// CLI Entry Point (`xtask wp14-m0 <step> ...`)
// ============================================================================

/// Execute `xtask wp14-m0 <step> ...` reading world directory, world id, and seed from
/// the sandbox environment (`FDCARE_WORLD_DIR`, `FDCARE_WORLD_ID`, `FDCARE_SEED`).
#[must_use]
pub fn execute_wp14_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/.wp14-standalone"));
    let world_id = std::env::var("FDCARE_WORLD_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "sim-wp14-m0-001".to_owned());
    let seed = std::env::var("FDCARE_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(51);

    execute_wp14_subcommand_in_sandbox(args, repo_root, &world_dir, &world_id, seed)
}

/// Execute `xtask wp14-m0 <step> ...` against an explicit isolated sandbox directory,
/// synthetic Sim `world_id`, and deterministic `seed`.
#[must_use]
pub fn execute_wp14_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let Some(step) = args.first().map(String::as_str) else {
        return (2, String::new(), wp14_usage());
    };
    let rest = &args[1..];
    match step {
        "-h" | "--help" | "help" => (0, wp14_usage(), String::new()),
        "decedent-gen" => step_decedent_gen(rest, repo_root, world_dir, world_id, seed),
        "ops-gate" => step_ops_gate(rest, world_dir, world_id, seed),
        "authz-packet" => step_authz_packet(rest, repo_root, world_dir, world_id),
        "ledger-commit" => step_ledger_commit(rest, world_dir, world_id, seed),
        "refuse-152" => step_refuse_152(),
        "refuse-153" => step_refuse_153(),
        "refuse-340" => step_refuse_340(repo_root, world_id),
        "refuse-325" => step_refuse_325(repo_root),
        other => (
            2,
            String::new(),
            format!("unknown `xtask wp14-m0` step '{other}'\n{}", wp14_usage()),
        ),
    }
}

fn wp14_usage() -> String {
    "Usage: xtask wp14-m0 <decedent-gen|ops-gate|authz-packet|ledger-commit|refuse-152|refuse-153|refuse-340|refuse-325> [flags]\n"
        .to_owned()
}

fn parse_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn resolve_sandbox_rel(world_dir: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.trim().is_empty() || rel.starts_with('/') || rel.starts_with('\\') || rel.contains("..")
    {
        return Err(format!("unsafe sandbox-relative path '{rel}'"));
    }
    Ok(world_dir.join(rel))
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn usd(dollars: i128) -> Money {
    Money::from_minor(FaUnitRef::usd(), dollars * 100)
}

fn refusal_json_and_err(
    code: u16,
    name: &str,
    exit_code: i32,
    fix: &str,
    extra_json_fields: &str,
    detail: &str,
) -> (i32, String, String) {
    let extra = if extra_json_fields.is_empty() {
        String::new()
    } else {
        format!(",{extra_json_fields}")
    };
    let stdout = format!(
        "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{code}\",\"refusal_name\":\"{}\",\"exit_code\":{exit_code},\"refusal_fix\":\"{}\"{extra}}}\n",
        json_escape(name),
        json_escape(fix)
    );
    let stderr = format!("FDCARE-REF-{code} {name} (exit {exit_code}): {detail} [fix: {fix}]\n");
    (exit_code, stdout, stderr)
}

// ============================================================================
// Step 0 & Negative Step 6: BD-052 Out-of-Process `fdcare-sealer decedent-gen`
// ============================================================================

fn step_decedent_gen(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let count_str = parse_flag(args, "--count").unwrap_or_else(|| "4".to_owned());
    let out_rel = parse_flag(args, "--out").unwrap_or_else(|| "wp14/decedents.fdsb".to_owned());
    let planted_name = has_flag(args, "--planted-name");
    let omit_output = has_flag(args, "--omit-output");

    let out_full = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply a sandbox-relative output path without '..'",
                "",
                &detail,
            );
        }
    };

    let sealer_bin = match resolve_or_build_fdcare_sealer_bin(repo_root) {
        Ok(p) => p,
        Err(detail) => {
            return (
                5,
                String::new(),
                format!("wp14-m0 decedent-gen failed to resolve `{SEALER_BIN_NAME}`: {detail}\n"),
            );
        }
    };

    let mut cmd = Command::new(&sealer_bin);
    cmd.current_dir(repo_root)
        .arg("decedent-gen")
        .arg("--world-id")
        .arg(world_id)
        .arg("--seed")
        .arg(seed.to_string())
        .arg("--count")
        .arg(&count_str);

    if !omit_output && !planted_name {
        cmd.arg("--out").arg(&out_full);
    }
    if planted_name {
        cmd.arg("--planted-name");
    }

    let output = match cmd.output() {
        Ok(o) => o,
        Err(e) => {
            return (
                5,
                String::new(),
                format!(
                    "failed to spawn out-of-process `{}`: {e}\n",
                    sealer_bin.display()
                ),
            );
        }
    };
    let code = output.status.code().unwrap_or(5);
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (code, stdout, stderr)
}

// ============================================================================
// Step 1: BD-051 Real `fdcare-world::ops` (`GATE-OPS-01` + synthetic batch)
// ============================================================================

// Check the emitted intervals independently of the search. These two public
// Sim requests are proposals only. Neither can release or start a retort.
fn delayed_loads(preheat: u32, hold: u32, ready: u32) -> Result<String, String> {
    use fdcare_world::ops::retort::evaluate_single_retort;
    let machines = [
        RetortConfig {
            cold_preheat_min: preheat,
            warm_hold_window_min: hold,
            ..RetortConfig::default_cold(true)
        },
        RetortConfig::default_cold(false),
    ];
    let jobs = [
        CremationJob::bariatric("A", 0),
        CremationJob::bariatric("B", ready),
    ];
    let plan = solve_two_retort_hot_loading(machines, &jobs).map_err(|e| e.to_string())?;
    let (eager_finish, eager_fuel, ..) =
        evaluate_single_retort(0, machines[0], &jobs, &[0, 1]).map_err(|e| e.to_string())?;
    let [a, b] = plan.schedule.as_slice() else {
        return Err("expected exactly two proposed cycles".to_owned());
    };
    let first = a.cycle_start_min;
    let finish = b.cycle_end_min;
    let expected_first = ready - 180 - hold;
    if (a.retort_index, b.retort_index, a.job_index, b.job_index) != (0, 0, 0, 1)
        || first != expected_first
        || a.preheat_start_min.and_then(|t| t.checked_add(preheat)) != Some(first)
        || a.cycle_end_min != first + 180
        || b.cycle_start_min != ready
        || b.cycle_start_min.checked_sub(a.cycle_end_min) != Some(hold)
        || finish != ready + 180
        || a.hot_loaded
        || !b.hot_loaded
        || b.preheat_start_min.is_some()
        || (a.therms_used, b.therms_used) != (33, 12)
        || (plan.makespan_min, plan.total_therms) != (finish, 45)
        || (
            plan.cold_starts,
            plan.hot_loaded_cycles,
            plan.schedules_evaluated,
        ) != (1, 1, 2)
        || (eager_finish, eager_fuel) != ((2 * preheat + 180).max(ready) + 180, 66)
    {
        return Err(format!(
            "waiting or baseline failed for release {ready}: {plan:?}"
        ));
    }
    Ok(format!(
        r#"{{"preheat":{preheat},"hold":{hold},"ready":{ready},"first":{first},"finish":{finish},"therms":{},"eager_finish":{eager_finish},"eager_therms":{eager_fuel}}}"#,
        plan.total_therms
    ))
}

fn step_ops_gate(
    args: &[String],
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let decedents_rel =
        parse_flag(args, "--decedents").unwrap_or_else(|| "wp14/decedents.fdsb".to_owned());
    let out_rel = parse_flag(args, "--out").unwrap_or_else(|| "wp14/ops-gate-01.json".to_owned());
    let omit_output = has_flag(args, "--omit-output");

    let decedents_full = match resolve_sandbox_rel(world_dir, &decedents_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply a valid sandbox-relative --decedents path",
                "",
                &detail,
            );
        }
    };
    let out_full = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply a valid sandbox-relative --out path",
                "",
                &detail,
            );
        }
    };

    let raw_batch = match fs::read(&decedents_full) {
        Ok(b) => b,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd052-decedent-gen first to emit FMT-SYNDEC-BATCH-1 decedents",
                &format!("\"missing_input\":\"{}\"", json_escape(&decedents_rel)),
                &format!("missing upstream synthetic decedents '{decedents_rel}': {e}"),
            );
        }
    };
    let decedents = match decode_syndec_batch(&raw_batch) {
        Ok(d) => d,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply valid FMT-SYNDEC-BATCH-1 bytes from fdcare-sealer decedent-gen",
                "",
                &detail,
            );
        }
    };
    let decedents_digest = Digest32::blake3(&raw_batch).to_hex();

    // 1. KA-DC-1: Erlang-B B(10, 18) exact rational check.
    let Ok(load_10) = OfferedLoad::new(10.0) else {
        return refusal_json_and_err(
            153,
            "InfeasibleItinerary",
            3,
            "fdcare ops card <cand> --witness",
            "",
            "invalid load 10.0",
        );
    };
    let b_10_18 = erlang_b(load_10, 18).value();
    let exact_b_10_18 = 122_070_312_500.0 / 17_090_846_263_049.0;
    let ka_dc_1_ok = (b_10_18 - exact_b_10_18).abs() < 1e-12;

    // 2. KA-DC-30: 2 x 9 bays at load 5 -> 3.75%; pooled 18 at load 10 -> 0.71%; <=1% needs 22 vs 18.
    let ka_dc_30_ok = match (OfferedLoad::new(5.0), Probability::new(0.01)) {
        (Ok(l5), Ok(p01)) => match compare_cooler_pooling(2, 9, l5, p01) {
            Ok(pool) => {
                let exact_b_5_9 = 390_625.0 / 10_428_406.0;
                (pool.separate_blocking.value() - exact_b_5_9).abs() < 1e-12
                    && (pool.pooled_blocking.value() - exact_b_10_18).abs() < 1e-12
                    && pool.separate_slots_for_target == 22
                    && pool.pooled_slots_for_target == 18
            }
            Err(_) => false,
        },
        _ => false,
    };

    // 3. B4 FS-1 Cooler: M/G/32/32 at 7500/365 -> 0.465% (min 31, 30 fails) and 12000/365 -> 14.321% (min 45, 44 fails).
    let fs1_cooler_ok = match (
        OfferedLoad::from_ratio(7500, 365),
        OfferedLoad::from_ratio(12000, 365),
        Probability::new(0.01),
    ) {
        (Ok(base), Ok(surge), Ok(tgt)) => {
            let b_base = erlang_b(base, 32).value();
            let b_surge = erlang_b(surge, 32).value();
            match (
                min_slots_for_blocking(base, tgt),
                min_slots_for_blocking(surge, tgt),
            ) {
                (Ok(min_base), Ok(min_surge)) => {
                    (b_base - 0.004_651).abs() < 1e-5
                        && (b_surge - 0.143_212).abs() < 1e-5
                        && min_base == 31
                        && min_surge == 45
                        && erlang_b(base, 30).value() > 0.01
                        && erlang_b(surge, 44).value() > 0.01
                }
                _ => false,
            }
        }
        _ => false,
    };

    // 4. Erlang-A table (4 settings within 1e-5).
    let ea_rows = [
        (8.0, 2_u32, 0.164_308, 0.124_956),
        (8.0, 3, 0.042_171, 0.028_607),
        (20.0, 3, 0.250_734, 0.174_340),
        (20.0, 4, 0.114_421, 0.072_017),
    ];
    let erlang_a_ok = ea_rows.iter().all(|&(lam, n, ew, ea)| {
        ErlangAParams::new(lam, 10.0, 60.0, n)
            .and_then(erlang_a)
            .is_ok_and(|res| {
                (res.prob_wait.value() - ew).abs() < 1e-5
                    && (res.prob_abandon.value() - ea).abs() < 1e-5
            })
    });

    // 5. KA-DC-27: M_t/G/inf sinusoidal integrated load & Poisson tail.
    let ka_dc_27_ok = match (
        SinusoidalArrivalSpec::new(8.0 * 202.4 / 365.0, 0.114, 365.0),
        StayDistribution::deterministic(5.0),
    ) {
        (Ok(arr), Ok(stay_det)) => match (
            mt_g_inf_integrated_load(arr, stay_det, 91.25),
            mt_g_inf_integrated_load_quadrature(arr, stay_det, 91.25, 2000),
            mt_g_inf_occupancy_tail(arr, stay_det, 91.25, 33),
        ) {
            (Ok(m_closed), Ok(m_quad), Ok((_, tail33))) => {
                let cdf32 = poisson_cdf(m_closed, 32).value();
                (m_closed.erlangs() - m_quad.erlangs()).abs() < 1e-10
                    && (tail33.value() + cdf32 - 1.0).abs() < 1e-12
            }
            _ => false,
        },
        _ => false,
    };

    // 6. KA-DC-28: Two-retort hot-loading optimal makespan (405 min, 102 therms, 3 hot-loads)
    //    + schedule the live synthetic decedent cases from BD-052 on the same retort kernel!
    let retorts = [
        RetortConfig::default_cold(true),
        RetortConfig::default_cold(true),
    ];
    let ka28_jobs = [
        CremationJob::standard("STD-1", 0),
        CremationJob::standard("STD-2", 0),
        CremationJob::standard("STD-3", 0),
        CremationJob::bariatric("BAR-1", 0),
        CremationJob::bariatric("BAR-2", 0),
    ];
    let ka_dc_28_ok = solve_two_retort_hot_loading(retorts, &ka28_jobs).is_ok_and(|sol| {
        sol.makespan_min == 405 && sol.total_therms == 102 && sol.hot_loaded_cycles == 3
    });
    let [two_large, long_preheat] = match [delayed_loads(45, 60, 300), delayed_loads(90, 30, 301)] {
        [Ok(a), Ok(b)] => [a, b],
        [Err(error), _] | [_, Err(error)] => return (8, String::new(), error),
    };
    let retort_source = Digest32::blake3(include_bytes!(
        "../../crates/fdcare-world/src/ops/retort.rs"
    ))
    .to_hex();

    let synth_retort_jobs: Vec<CremationJob> = decedents
        .iter()
        .enumerate()
        .map(|(i, rec)| {
            let label = format!("CASE-{}", rec.case_id.as_u64());
            if i == 0 {
                CremationJob::bariatric(label, 0)
            } else {
                CremationJob::standard(label, 0)
            }
        })
        .collect();
    let synth_retort_sol = match solve_two_retort_hot_loading(retorts, &synth_retort_jobs) {
        Ok(s) => s,
        Err(err) => {
            return refusal_json_and_err(
                err.code(),
                "OpsError",
                3,
                "fdcare ops capacity show --class C",
                "",
                &err.to_string(),
            );
        }
    };

    // 7. KA-DC-31: $80 feasible trade optimum + $87.50 FIFO mean + Infeasible witness (153)
    //    + exact trade routing over the live synthetic decedent cases from BD-052!
    let ka31_cases = match (
        TradeCase::new("A", usd(25), usd(55)),
        TradeCase::new("B", usd(25), usd(70)),
    ) {
        (Ok(a), Ok(b)) => [a, b],
        _ => {
            return refusal_json_and_err(
                153,
                "InfeasibleItinerary",
                3,
                "fdcare ops card <cand> --witness",
                "",
                "failed to construct KA-DC-31 cases",
            );
        }
    };
    let cap_1_1 = TradeCapacity {
        internal_slots: 1,
        trade_slots: 1,
    };
    let ka_dc_31_ok = match (
        solve_trade_routing_exact(&ka31_cases, cap_1_1),
        evaluate_trade_fifo_order(&ka31_cases, &[0, 1], cap_1_1),
        evaluate_trade_fifo_order(&ka31_cases, &[1, 0], cap_1_1),
        solve_trade_routing_exact(
            &ka31_cases,
            TradeCapacity {
                internal_slots: 0,
                trade_slots: 1,
            },
        ),
    ) {
        (
            Ok(TradeOutcome::Feasible(opt)),
            Ok(TradeOutcome::Feasible(f1)),
            Ok(TradeOutcome::Feasible(f2)),
            Ok(TradeOutcome::Infeasible(w)),
        ) => {
            let avg_cents = f1
                .total_cost
                .checked_add(&f2.total_cost)
                .map(|m| m.mantissa() / 2)
                .unwrap_or(0);
            opt.total_cost == usd(80)
                && opt.routes
                    == vec![
                        ("A".to_owned(), TradeRoute::Trade),
                        ("B".to_owned(), TradeRoute::Internal),
                    ]
                && f1.total_cost == usd(95)
                && f2.total_cost == usd(80)
                && avg_cents == 8_750
                && w.refusal.code == 153
                && w.refusal.exit_code == 3
                && w.slot_deficit == 1
        }
        _ => false,
    };

    // Route the live synthetic decedent cases through exact i128 trade routing.
    let mut synth_trade_cases = Vec::with_capacity(decedents.len());
    for (idx, rec) in decedents.iter().enumerate() {
        let internal_cost = usd(25 + i128::try_from(idx % 3).unwrap_or(0) * 5);
        let trade_cost = usd(55 + i128::try_from(idx).unwrap_or(0) * 15);
        match TradeCase::new(
            format!("CASE-{}", rec.case_id.as_u64()),
            internal_cost,
            trade_cost,
        ) {
            Ok(tc) => synth_trade_cases.push(tc),
            Err(e) => {
                return refusal_json_and_err(
                    e.code(),
                    "OpsError",
                    3,
                    "fdcare ops card <cand> --witness",
                    "",
                    &e.to_string(),
                );
            }
        }
    }
    let synth_cap = TradeCapacity {
        internal_slots: decedents.len().div_ceil(2),
        trade_slots: decedents.len() / 2 + 1,
    };
    let synth_trade_cost_minor = match solve_trade_routing_exact(&synth_trade_cases, synth_cap) {
        Ok(TradeOutcome::Feasible(alloc)) => alloc.total_cost.mantissa(),
        Ok(TradeOutcome::Infeasible(w)) => {
            return refusal_json_and_err(
                w.refusal.code,
                w.refusal.name,
                i32::from(w.refusal.exit_code),
                w.refusal.fix,
                &format!("\"slot_deficit\":{}", w.slot_deficit),
                &w.refusal.detail,
            );
        }
        Err(e) => {
            return refusal_json_and_err(
                e.code(),
                "OpsError",
                3,
                "fdcare ops card <cand> --witness",
                "",
                &e.to_string(),
            );
        }
    };

    // 8. FL Trust Arithmetic ($4,350 vs $4,160 -> $190/contract, $38,000 on 200 contracts).
    let fl_contract = FlPreneedContract {
        services_price: usd(3_500),
        merchandise: vec![
            FlPreneedMerchandiseItem {
                sku: "ITEM-1".to_owned(),
                retail_price: usd(1_000),
                wholesale_cost: usd(100),
            },
            FlPreneedMerchandiseItem {
                sku: "ITEM-2".to_owned(),
                retail_price: usd(1_500),
                wholesale_cost: usd(1_000),
            },
        ],
        cash_advances: usd(500),
    };
    let fl_trust_ok = compare_fl_trust_paths(&fl_contract, 200).is_ok_and(|cmp| {
        cmp.per_item_deposit == usd(4_350)
            && cmp.pooled_aggregate_deposit == usd(4_160)
            && cmp.per_contract_delta == usd(190)
            && cmp.cohort_delta == usd(38_000)
    });

    let all_ok = ka_dc_1_ok
        && ka_dc_30_ok
        && fs1_cooler_ok
        && erlang_a_ok
        && ka_dc_27_ok
        && ka_dc_28_ok
        && ka_dc_31_ok
        && fl_trust_ok;

    let receipt_body = format!(
        "{{\"ok\":{all_ok},\"gate_id\":\"GATE-OPS-01\",\"role\":\"proposal\",\"retort_source\":\"{retort_source}\",\"two_large\":{two_large},\"long_preheat\":{long_preheat},\"world_id\":\"{}\",\"seed\":{seed},\"decedents_input\":\"{}\",\"decedents_digest\":\"{decedents_digest}\",\"decedents_consumed\":{},\"synthetic_cases_scheduled\":{},\"synthetic_retort_makespan_min\":{},\"synthetic_retort_therms\":{},\"synthetic_trade_cost_minor\":{synth_trade_cost_minor},\"ka_dc_1_ok\":{ka_dc_1_ok},\"ka_dc_30_ok\":{ka_dc_30_ok},\"fs1_cooler_ok\":{fs1_cooler_ok},\"erlang_a_ok\":{erlang_a_ok},\"ka_dc_27_ok\":{ka_dc_27_ok},\"ka_dc_28_ok\":{ka_dc_28_ok},\"ka_dc_31_ok\":{ka_dc_31_ok},\"fl_trust_ok\":{fl_trust_ok}}}\n",
        json_escape(world_id),
        json_escape(&decedents_rel),
        decedents.len(),
        synth_retort_jobs.len(),
        synth_retort_sol.makespan_min,
        synth_retort_sol.total_therms,
    );

    if !omit_output {
        if let Some(parent) = out_full.parent()
            && let Err(e) = fs::create_dir_all(parent)
        {
            return (
                5,
                String::new(),
                format!("failed to create ops receipt dir: {e}\n"),
            );
        }
        if let Err(e) = fs::write(&out_full, receipt_body.as_bytes()) {
            return (
                5,
                String::new(),
                format!("failed to write ops receipt '{}': {e}\n", out_rel),
            );
        }
    }

    let exit_code = if all_ok { 0 } else { 8 };
    (exit_code, receipt_body, String::new())
}

// ============================================================================
// Step 2: BD-008 Non-Minting `ActPacketDraft` Bound to BD-052 + BD-051 Outputs
// ============================================================================

fn load_live_authz_engine(repo_root: &Path) -> Result<AuthzEngine, String> {
    let acts_raw = fs::read_to_string(repo_root.join("registries/reserved_acts.toml"))
        .map_err(|e| format!("failed to read registries/reserved_acts.toml: {e}"))?;
    let il_raw = fs::read_to_string(repo_root.join("registries/interlocks.toml"))
        .map_err(|e| format!("failed to read registries/interlocks.toml: {e}"))?;
    let reg = ReservedActRegistry::from_toml(&acts_raw, &il_raw)
        .map_err(|e| format!("failed to parse reserved_acts/interlocks registries: {e}"))?;
    AuthzEngine::new(reg).map_err(|errs| format!("reserved_acts validation failed: {errs:?}"))
}

fn step_authz_packet(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
) -> (i32, String, String) {
    let decedents_rel =
        parse_flag(args, "--decedents").unwrap_or_else(|| "wp14/decedents.fdsb".to_owned());
    let ops_rel = parse_flag(args, "--ops").unwrap_or_else(|| "wp14/ops-gate-01.json".to_owned());
    let out_rel = parse_flag(args, "--out").unwrap_or_else(|| "wp14/act-packet.json".to_owned());
    let omit_output = has_flag(args, "--omit-output");

    let decedents_full = match resolve_sandbox_rel(world_dir, &decedents_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply a valid --decedents path",
                "",
                &detail,
            );
        }
    };
    let ops_full = match resolve_sandbox_rel(world_dir, &ops_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply a valid --ops path",
                "",
                &detail,
            );
        }
    };
    let out_full = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply a valid --out path",
                "",
                &detail,
            );
        }
    };

    let raw_batch = match fs::read(&decedents_full) {
        Ok(b) => b,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd052-decedent-gen first",
                &format!("\"missing_input\":\"{}\"", json_escape(&decedents_rel)),
                &format!("missing upstream decedents '{decedents_rel}': {e}"),
            );
        }
    };
    let decedents = match decode_syndec_batch(&raw_batch) {
        Ok(d) => d,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "re-run bd052-decedent-gen",
                "",
                &detail,
            );
        }
    };
    let ops_bytes = match fs::read(&ops_full) {
        Ok(b) => b,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd051-ops-known-answers first",
                &format!("\"missing_input\":\"{}\"", json_escape(&ops_rel)),
                &format!("missing upstream ops receipt '{ops_rel}': {e}"),
            );
        }
    };

    let engine = match load_live_authz_engine(repo_root) {
        Ok(e) => e,
        Err(detail) => {
            return refusal_json_and_err(
                526,
                "RegistryIntegrity",
                8,
                "verify registries/reserved_acts.toml and registries/interlocks.toml",
                "",
                &detail,
            );
        }
    };

    let world_instance = match WorldInstance::mint(world_id) {
        Ok(w) => w,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "use a valid Sim world id",
                "",
                &e.to_string(),
            );
        }
    };
    let world_ref = WorldRef::new(WorldKind::Sim, world_instance);
    let primary = &decedents[0];
    let ops_digest = Digest32::blake3(&ops_bytes);

    let req = ActPacketRequest {
        world: world_ref,
        act_id: "DispositionReleased".to_owned(),
        jurisdiction: "US-TX".to_owned(),
        stage: Some("retort".to_owned()),
        subject: SubjectId::Unit(primary.primary_unit_id),
        evidence_digests: vec![primary.record_anchor.as_digest(), ops_digest],
    };

    let mut sink = VecAuthzTraceSink::new();
    let draft = match engine.prepare_act_packet(&req, &mut sink) {
        Ok(d) => d,
        Err(refusal) => {
            return refusal_json_and_err(
                refusal.code(),
                "ActsRefusal",
                i32::from(refusal.exit_code()),
                &refusal.fix(),
                "",
                &refusal.to_string(),
            );
        }
    };

    let packet_json = format!(
        "{{\"ok\":true,\"mints_human_act\":false,\"act_id\":\"{}\",\"jurisdiction\":\"{}\",\"stage\":\"retort\",\"subject_unit_id\":{},\"decedent_key\":\"{}\",\"ops_digest\":\"{}\",\"packet_digest\":\"{}\",\"hard_items_count\":{},\"resolved_indeterminate\":{}}}\n",
        json_escape(&draft.act_id),
        json_escape(&draft.jurisdiction),
        primary.primary_unit_id.as_u64(),
        primary.decedent_key.as_digest().to_hex(),
        ops_digest.to_hex(),
        draft.packet_digest.to_hex(),
        draft.hard_items.len(),
        draft.resolved_indeterminate
    );

    if !omit_output {
        if let Some(parent) = out_full.parent()
            && let Err(e) = fs::create_dir_all(parent)
        {
            return (
                5,
                String::new(),
                format!("failed to create packet dir: {e}\n"),
            );
        }
        if let Err(e) = fs::write(&out_full, packet_json.as_bytes()) {
            return (
                5,
                String::new(),
                format!("failed to write act packet '{}': {e}\n", out_rel),
            );
        }
    }

    (0, packet_json, String::new())
}

// ============================================================================
// Step 3: BD-031 Real On-Disk `fdcare-ledger` Commit, Verify & Cold Replay
// ============================================================================

struct Wp14FsStore {
    root: PathBuf,
    key_seed: Vec<u8>,
    leases: BTreeMap<(WorldKind, CellId, u64), u64>,
    next_lease_token: u64,
}

impl Wp14FsStore {
    fn open(root: PathBuf, key_seed: &[u8]) -> Result<Self, LedgerRefusal> {
        fs::create_dir_all(root.join("cas")).map_err(|e| Self::map_io("open_cas_dir", e))?;
        fs::create_dir_all(root.join("cells")).map_err(|e| Self::map_io("open_cells_dir", e))?;
        Ok(Self {
            root,
            key_seed: key_seed.to_vec(),
            leases: BTreeMap::new(),
            next_lease_token: 1,
        })
    }

    fn world_dir(world: WorldKind) -> &'static str {
        match world {
            WorldKind::Sim => "sim",
            WorldKind::Replay => "replay",
            WorldKind::Shadow => "shadow",
            WorldKind::Real => "real",
        }
    }

    fn cas_path(&self, world: WorldKind, digest: Digest32) -> PathBuf {
        self.root
            .join("cas")
            .join(Self::world_dir(world))
            .join(format!("{}.obj", digest.to_hex()))
    }

    fn cell_dir(&self, world: WorldKind, cell: CellId) -> PathBuf {
        self.root
            .join("cells")
            .join(Self::world_dir(world))
            .join(cell.cli_slug())
    }

    fn segment_path(&self, world: WorldKind, cell: CellId, epoch: u64, seg_idx: u64) -> PathBuf {
        self.cell_dir(world, cell)
            .join(format!("ep{epoch:08}_seg{seg_idx:08}.fdlg"))
    }

    fn head_path(&self, world: WorldKind, cell: CellId) -> PathBuf {
        self.cell_dir(world, cell).join("committed_head.bin")
    }

    fn active_epoch_path(&self, world: WorldKind, cell: CellId) -> PathBuf {
        self.cell_dir(world, cell).join("active_epoch.txt")
    }

    fn handovers_path(&self, world: WorldKind, cell: CellId) -> PathBuf {
        self.cell_dir(world, cell).join("handovers.bin")
    }

    fn quarantine_path(&self, world: WorldKind, cell: CellId) -> PathBuf {
        self.cell_dir(world, cell).join("quarantine.txt")
    }

    fn map_io(op: &'static str, err: std::io::Error) -> LedgerRefusal {
        LedgerRefusal::StoreIo {
            op,
            detail: err.to_string(),
        }
    }

    fn atomic_write_file(op: &'static str, path: &Path, bytes: &[u8]) -> Result<(), LedgerRefusal> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Self::map_io(op, e))?;
        }
        let tmp = path.with_extension("tmp");
        let mut f = File::create(&tmp).map_err(|e| Self::map_io(op, e))?;
        f.write_all(bytes).map_err(|e| Self::map_io(op, e))?;
        f.sync_all().map_err(|e| Self::map_io(op, e))?;
        drop(f);
        fs::rename(&tmp, path).map_err(|e| Self::map_io(op, e))?;
        Ok(())
    }

    fn sync_dir_path(op: &'static str, dir: &Path) -> Result<(), LedgerRefusal> {
        fs::create_dir_all(dir).map_err(|e| Self::map_io(op, e))?;
        let d = File::open(dir).map_err(|e| Self::map_io(op, e))?;
        d.sync_all().map_err(|e| Self::map_io(op, e))?;
        Ok(())
    }
}

impl Store for Wp14FsStore {
    fn put_cas_object(
        &mut self,
        world: WorldKind,
        digest: Digest32,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        let p = self.cas_path(world, digest);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| Self::map_io("put_cas_object", e))?;
        }
        let mut f = File::create(&p).map_err(|e| Self::map_io("put_cas_object", e))?;
        f.write_all(bytes)
            .map_err(|e| Self::map_io("put_cas_object", e))?;
        Ok(())
    }

    fn fsync_cas(&mut self, world: WorldKind, digest: Digest32) -> Result<(), LedgerRefusal> {
        let p = self.cas_path(world, digest);
        let f = OpenOptions::new()
            .read(true)
            .open(&p)
            .map_err(|e| Self::map_io("fsync_cas", e))?;
        f.sync_all().map_err(|e| Self::map_io("fsync_cas", e))?;
        if let Some(parent) = p.parent() {
            Self::sync_dir_path("fsync_cas_dir", parent)?;
        }
        Ok(())
    }

    fn read_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<Option<Vec<u8>>, LedgerRefusal> {
        let p = self.cas_path(world, digest);
        if !p.exists() {
            return Ok(None);
        }
        let bytes = fs::read(&p).map_err(|e| Self::map_io("read_cas_object", e))?;
        Ok(Some(bytes))
    }

    fn has_durable_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<bool, LedgerRefusal> {
        Ok(self.cas_path(world, digest).exists())
    }

    fn append_segment_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        self.append_segment_part_bytes(world, cell, epoch, 0, bytes)
    }

    fn fsync_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<(), LedgerRefusal> {
        self.fsync_segment_part(world, cell, epoch, 0)
    }

    fn read_segment_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<Vec<u8>, LedgerRefusal> {
        self.read_segment_part_bytes(world, cell, epoch, 0)
    }

    fn truncate_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        new_len: usize,
    ) -> Result<(), LedgerRefusal> {
        self.truncate_segment_part(world, cell, epoch, 0, new_len)
    }

    fn list_segment_indices(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<Vec<u64>, LedgerRefusal> {
        let dir = self.cell_dir(world, cell);
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let prefix = format!("ep{epoch:08}_seg");
        let mut indices = Vec::new();
        for entry in fs::read_dir(&dir).map_err(|e| Self::map_io("list_segment_indices", e))? {
            let entry = entry.map_err(|e| Self::map_io("list_segment_indices", e))?;
            let name = entry.file_name();
            let Some(s) = name.to_str() else { continue };
            if let Some(rest) = s.strip_prefix(&prefix)
                && let Some(num_str) = rest.strip_suffix(".fdlg")
                && let Ok(idx) = num_str.parse::<u64>()
                && entry
                    .metadata()
                    .map_err(|e| Self::map_io("list_segment_indices", e))?
                    .len()
                    > 0
            {
                indices.push(idx);
            }
        }
        indices.sort_unstable();
        Ok(indices)
    }

    fn append_segment_part_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        let p = self.segment_path(world, cell, epoch, segment_index);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| Self::map_io("append_segment_part_bytes", e))?;
        }
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&p)
            .map_err(|e| Self::map_io("append_segment_part_bytes", e))?;
        f.write_all(bytes)
            .map_err(|e| Self::map_io("append_segment_part_bytes", e))?;
        Ok(())
    }

    fn fsync_segment_part(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
    ) -> Result<(), LedgerRefusal> {
        let p = self.segment_path(world, cell, epoch, segment_index);
        let f = OpenOptions::new()
            .read(true)
            .open(&p)
            .map_err(|e| Self::map_io("fsync_segment_part", e))?;
        f.sync_all()
            .map_err(|e| Self::map_io("fsync_segment_part", e))?;
        Ok(())
    }

    fn read_segment_part_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
    ) -> Result<Vec<u8>, LedgerRefusal> {
        let p = self.segment_path(world, cell, epoch, segment_index);
        if !p.exists() {
            return Ok(Vec::new());
        }
        fs::read(&p).map_err(|e| Self::map_io("read_segment_part_bytes", e))
    }

    fn truncate_segment_part(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
        new_len: usize,
    ) -> Result<(), LedgerRefusal> {
        let p = self.segment_path(world, cell, epoch, segment_index);
        if !p.exists() {
            return Ok(());
        }
        let f = OpenOptions::new()
            .write(true)
            .open(&p)
            .map_err(|e| Self::map_io("truncate_segment_part", e))?;
        f.set_len(new_len as u64)
            .map_err(|e| Self::map_io("truncate_segment_part", e))?;
        f.sync_all()
            .map_err(|e| Self::map_io("truncate_segment_part", e))?;
        Ok(())
    }

    fn write_committed_head(
        &mut self,
        world: WorldKind,
        head: CommittedHead,
    ) -> Result<(), LedgerRefusal> {
        let p = self.head_path(world, head.cell);
        Self::atomic_write_file("write_committed_head", &p, &head.to_canonical_bytes())?;
        let ep_p = self.active_epoch_path(world, head.cell);
        let cur = self.active_epoch(world, head.cell)?.unwrap_or(0);
        if head.epoch >= cur {
            Self::atomic_write_file(
                "write_active_epoch",
                &ep_p,
                head.epoch.to_string().as_bytes(),
            )?;
        }
        Ok(())
    }

    fn fsync_head(&mut self, world: WorldKind, cell: CellId) -> Result<(), LedgerRefusal> {
        let p = self.head_path(world, cell);
        let f = OpenOptions::new()
            .read(true)
            .open(&p)
            .map_err(|e| Self::map_io("fsync_head", e))?;
        f.sync_all().map_err(|e| Self::map_io("fsync_head", e))?;
        Ok(())
    }

    fn read_committed_head(
        &self,
        world: WorldKind,
        cell: CellId,
    ) -> Result<Option<CommittedHead>, LedgerRefusal> {
        let p = self.head_path(world, cell);
        if !p.exists() {
            return Ok(None);
        }
        let bytes = fs::read(&p).map_err(|e| Self::map_io("read_committed_head", e))?;
        Ok(Some(CommittedHead::decode_canonical(&bytes)?))
    }

    fn fsync_dir(&mut self, world: WorldKind, cell: CellId) -> Result<(), LedgerRefusal> {
        let dir = self.cell_dir(world, cell);
        Self::sync_dir_path("fsync_dir", &dir)
    }

    fn acquire_writer_lease(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<WriterLease, LedgerRefusal> {
        if let Some(active) = self.active_epoch(world, cell)?
            && epoch < active
        {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: format!("stale epoch {epoch} fenced by active epoch {active}"),
            });
        }
        let key = (world, cell, epoch);
        if self.leases.contains_key(&key) {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: "writer lease already held".to_owned(),
            });
        }
        let token = self.next_lease_token;
        self.next_lease_token = self.next_lease_token.saturating_add(1);
        self.leases.insert(key, token);
        let ep_p = self.active_epoch_path(world, cell);
        let cur = self.active_epoch(world, cell)?.unwrap_or(0);
        if epoch >= cur {
            Self::atomic_write_file("write_active_epoch", &ep_p, epoch.to_string().as_bytes())?;
        }
        Ok(WriterLease {
            world,
            cell,
            epoch,
            token,
        })
    }

    fn release_writer_lease(&mut self, lease: WriterLease) -> Result<(), LedgerRefusal> {
        let key = (lease.world, lease.cell, lease.epoch);
        if self.leases.get(&key).copied() == Some(lease.token) {
            self.leases.remove(&key);
            Ok(())
        } else {
            Err(LedgerRefusal::WriterConflict {
                cell: lease.cell,
                epoch: lease.epoch,
                detail: "release non-active lease".to_owned(),
            })
        }
    }

    fn is_writer_lease_active(&self, lease: WriterLease) -> bool {
        if let Ok(Some(active)) = self.active_epoch(lease.world, lease.cell)
            && lease.epoch < active
        {
            return false;
        }
        self.leases
            .get(&(lease.world, lease.cell, lease.epoch))
            .copied()
            == Some(lease.token)
    }

    fn active_epoch(&self, world: WorldKind, cell: CellId) -> Result<Option<u64>, LedgerRefusal> {
        let p = self.active_epoch_path(world, cell);
        if p.exists() {
            let text = fs::read_to_string(&p).map_err(|e| Self::map_io("active_epoch", e))?;
            if let Ok(ep) = text.trim().parse::<u64>() {
                return Ok(Some(ep));
            }
        }
        Ok(self.read_committed_head(world, cell)?.map(|h| h.epoch))
    }

    fn record_epoch_handover(
        &mut self,
        world: WorldKind,
        handover: EpochHandover,
    ) -> Result<(), LedgerRefusal> {
        let cell = handover.cell;
        self.leases
            .retain(|&(w, c, e), _| !(w == world && c == cell && e <= handover.from_epoch));
        let mut all = self.read_epoch_handovers(world, cell)?;
        if !all.contains(&handover) {
            all.push(handover);
            all.sort_by_key(|h| (h.from_epoch, h.to_epoch));
        }
        let mut raw = Vec::with_capacity(all.len() * EPOCH_HANDOVER_LEN);
        for ho in &all {
            raw.extend_from_slice(&ho.to_canonical_bytes());
        }
        let ho_path = self.handovers_path(world, cell);
        Self::atomic_write_file("record_epoch_handover", &ho_path, &raw)?;
        let ep_p = self.active_epoch_path(world, cell);
        Self::atomic_write_file(
            "write_active_epoch",
            &ep_p,
            handover.to_epoch.to_string().as_bytes(),
        )?;
        Ok(())
    }

    fn read_epoch_handovers(
        &self,
        world: WorldKind,
        cell: CellId,
    ) -> Result<Vec<EpochHandover>, LedgerRefusal> {
        let p = self.handovers_path(world, cell);
        if !p.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read(&p).map_err(|e| Self::map_io("read_epoch_handovers", e))?;
        let mut out = Vec::new();
        for chunk in raw.chunks(EPOCH_HANDOVER_LEN) {
            out.push(EpochHandover::decode_canonical(chunk)?);
        }
        Ok(out)
    }

    fn quarantine_cell(&mut self, info: QuarantineInfo) {
        let p = self.quarantine_path(info.world, info.cell);
        let content = format!("{}\n{}", info.preserved_segment_len, info.detail);
        let _ = Self::atomic_write_file("quarantine_cell", &p, content.as_bytes());
    }

    fn quarantine_info(&self, world: WorldKind, cell: CellId) -> Option<QuarantineInfo> {
        let p = self.quarantine_path(world, cell);
        if !p.exists() {
            return None;
        }
        let text = fs::read_to_string(&p).ok()?;
        let mut lines = text.lines();
        let preserved_segment_len = lines
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        let detail = lines.collect::<Vec<_>>().join("\n");
        Some(QuarantineInfo {
            world,
            cell,
            detail,
            preserved_segment_len,
        })
    }

    fn cell_mac_key(&self, world: WorldKind, cell: CellId) -> Option<CellMacKey> {
        Some(CellMacKey::derive_for_test(&self.key_seed, world, cell))
    }
}

fn step_ledger_commit(
    args: &[String],
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let decedents_rel =
        parse_flag(args, "--decedents").unwrap_or_else(|| "wp14/decedents.fdsb".to_owned());
    let ops_rel = parse_flag(args, "--ops").unwrap_or_else(|| "wp14/ops-gate-01.json".to_owned());
    let packet_rel =
        parse_flag(args, "--packet").unwrap_or_else(|| "wp14/act-packet.json".to_owned());
    let ledger_rel = parse_flag(args, "--ledger-dir").unwrap_or_else(|| "wp14/ledger".to_owned());
    let out_rel = parse_flag(args, "--out").unwrap_or_else(|| "wp14/ledger-replay.json".to_owned());
    let omit_output = has_flag(args, "--omit-output");

    let decedents_full = match resolve_sandbox_rel(world_dir, &decedents_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "valid --decedents path",
                "",
                &detail,
            );
        }
    };
    let ops_full = match resolve_sandbox_rel(world_dir, &ops_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(248, "InvalidInput", 3, "valid --ops path", "", &detail);
        }
    };
    let packet_full = match resolve_sandbox_rel(world_dir, &packet_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "valid --packet path",
                "",
                &detail,
            );
        }
    };
    let ledger_full = match resolve_sandbox_rel(world_dir, &ledger_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "valid --ledger-dir path",
                "",
                &detail,
            );
        }
    };
    let out_full = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(248, "InvalidInput", 3, "valid --out path", "", &detail);
        }
    };

    let decedents_bytes = match fs::read(&decedents_full) {
        Ok(b) => b,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd052-decedent-gen first",
                &format!("\"missing_input\":\"{}\"", json_escape(&decedents_rel)),
                &format!("missing '{decedents_rel}': {e}"),
            );
        }
    };
    let decedents = match decode_syndec_batch(&decedents_bytes) {
        Ok(d) => d,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "re-run bd052-decedent-gen",
                "",
                &detail,
            );
        }
    };
    let ops_bytes = match fs::read(&ops_full) {
        Ok(b) => b,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd051-ops-known-answers first",
                &format!("\"missing_input\":\"{}\"", json_escape(&ops_rel)),
                &format!("missing '{ops_rel}': {e}"),
            );
        }
    };
    let packet_bytes = match fs::read(&packet_full) {
        Ok(b) => b,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd008-authz-packet-handoff first",
                &format!("\"missing_input\":\"{}\"", json_escape(&packet_rel)),
                &format!("missing '{packet_rel}': {e}"),
            );
        }
    };

    let seed_tag = format!("wp14-ledger-v1:{world_id}:{seed}");
    let mut store = match Wp14FsStore::open(ledger_full.clone(), seed_tag.as_bytes()) {
        Ok(s) => s,
        Err(e) => {
            return refusal_json_and_err(
                e.code(),
                "LedgerRefusal",
                i32::from(e.exit_code()),
                &e.fix(),
                "",
                &e.to_string(),
            );
        }
    };
    let mut sink = NoopTraceSink;

    let sim_time = |us: i64| {
        RecordTime::new(us, "sim_virtual_clock", 0).map_err(|e| format!("RecordTime: {e}"))
    };
    let (t0, t1, t2) = match (
        sim_time(1_767_225_600_000_000),
        sim_time(1_767_225_601_000_000),
        sim_time(1_767_225_602_000_000),
    ) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c),
        _ => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "valid sim timestamps",
                "",
                "sim RecordTime error",
            );
        }
    };

    // 1. Commit BD-052 synthetic decedent batch to CellId::Custody with ProtectedLabel binding.
    let mut cust_meta =
        MetadataContract::protected("sim_wp14_decedent_intake", RetentionClass::StatutoryCustody);
    for rec in &decedents {
        cust_meta.bind_protected_key(&rec.decedent_key);
    }
    let cust_rec =
        match LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .and_then(|mut w| {
                let res = w.append(
                    &mut store,
                    AppendRequest {
                        world: WorldKind::Sim,
                        kind: RecordKind::ClaimCommit,
                        body_bytes: decedents_bytes.clone(),
                        deps: Vec::new(),
                        recorded: t0,
                        metadata: cust_meta,
                        expected_seq: Some(0),
                    },
                    &mut sink,
                )?;
                w.close(&mut store)?;
                Ok(res)
            }) {
            Ok(r) => r,
            Err(e) => {
                return refusal_json_and_err(
                    e.code(),
                    "LedgerRefusal",
                    i32::from(e.exit_code()),
                    &e.fix(),
                    "",
                    &e.to_string(),
                );
            }
        };

    // 2. Commit BD-051 GATE-OPS-01 receipt to CellId::Reservation depending on Custody seq 0.
    let resv_rec = match LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Reservation,
        1,
        &mut sink,
    )
    .and_then(|mut w| {
        let res = w.append(
            &mut store,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::ClaimCommit,
                body_bytes: ops_bytes.clone(),
                deps: vec![(CellId::Custody, cust_rec.record.seq)],
                recorded: t1,
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(0),
            },
            &mut sink,
        )?;
        w.close(&mut store)?;
        Ok(res)
    }) {
        Ok(r) => r,
        Err(e) => {
            return refusal_json_and_err(
                e.code(),
                "LedgerRefusal",
                i32::from(e.exit_code()),
                &e.fix(),
                "",
                &e.to_string(),
            );
        }
    };

    // 3. Commit BD-008 ActPacketDraft to CellId::Effect depending on Custody seq 0 & Reservation seq 0.
    let eff_rec = match LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Effect, 1, &mut sink)
        .and_then(|mut w| {
            let res = w.append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::ClaimCommit,
                    body_bytes: packet_bytes.clone(),
                    deps: vec![
                        (CellId::Custody, cust_rec.record.seq),
                        (CellId::Reservation, resv_rec.record.seq),
                    ],
                    recorded: t2,
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(0),
                },
                &mut sink,
            )?;
            w.close(&mut store)?;
            Ok(res)
        }) {
        Ok(r) => r,
        Err(e) => {
            return refusal_json_and_err(
                e.code(),
                "LedgerRefusal",
                i32::from(e.exit_code()),
                &e.fix(),
                "",
                &e.to_string(),
            );
        }
    };
    drop(store);

    // 4. Cold-reopen a brand-new Wp14FsStore from disk, verify all 3 chains, snapshot Anchor,
    //    and replay twice proving 100% bit-identical replay digests!
    let mut cold_store = match Wp14FsStore::open(ledger_full, seed_tag.as_bytes()) {
        Ok(s) => s,
        Err(e) => {
            return refusal_json_and_err(
                e.code(),
                "LedgerRefusal",
                i32::from(e.exit_code()),
                &e.fix(),
                "",
                &e.to_string(),
            );
        }
    };
    let cells = [CellId::Custody, CellId::Reservation, CellId::Effect];
    let mut verified_records = 0u64;
    for &cell in &cells {
        match verify_cell(&mut cold_store, WorldKind::Sim, cell, 1, &mut sink) {
            Ok(v) if v.uncommitted_tail_bytes == 0 => {
                verified_records = verified_records.saturating_add(v.record_count);
            }
            Ok(v) => {
                return refusal_json_and_err(
                    235,
                    "LedgerCorrupt",
                    8,
                    "inspect uncommitted tail",
                    "",
                    &format!(
                        "unexpected uncommitted tail {} in {cell:?}",
                        v.uncommitted_tail_bytes
                    ),
                );
            }
            Err(e) => {
                return refusal_json_and_err(
                    e.code(),
                    "LedgerRefusal",
                    i32::from(e.exit_code()),
                    &e.fix(),
                    "",
                    &e.to_string(),
                );
            }
        }
    }

    let reader = LedgerReader::new(WorldKind::Sim);
    let anchor = match reader.snapshot_anchor(&mut cold_store, &cells, &mut sink) {
        Ok(a) => a,
        Err(e) => {
            return refusal_json_and_err(
                e.code(),
                "LedgerRefusal",
                i32::from(e.exit_code()),
                &e.fix(),
                "",
                &e.to_string(),
            );
        }
    };

    let mut run_cold_replay = || {
        let mut kc = CustodyProjectionKernel::new();
        let mut ko = OperationsProjectionKernel::new();
        let mut ks: [&mut dyn ReplayKernel; 2] = [&mut kc, &mut ko];
        replay_at_anchor(
            &mut cold_store,
            WorldKind::Sim,
            &anchor,
            &reader,
            &mut ks,
            &mut sink,
        )
    };

    let (r1, r2) = match (run_cold_replay(), run_cold_replay()) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            return refusal_json_and_err(
                e.code(),
                "LedgerRefusal",
                i32::from(e.exit_code()),
                &e.fix(),
                "",
                &e.to_string(),
            );
        }
    };

    if let Err(e) = verify_replay_match(&r1, &r2, &mut sink) {
        return refusal_json_and_err(
            e.code(),
            "LedgerRefusal",
            i32::from(e.exit_code()),
            &e.fix(),
            "",
            &e.to_string(),
        );
    }

    let cold_replay_bit_identical =
        r1.combined_digest == r2.combined_digest && r1.anchor_ref == r2.anchor_ref;

    let receipt = format!(
        "{{\"ok\":true,\"world_id\":\"{}\",\"seed\":{seed},\"records_committed\":3,\"verified_records\":{verified_records},\"replayed_records\":{},\"cells_verified\":3,\"chain_audit_ok\":true,\"cold_replay_bit_identical\":{cold_replay_bit_identical},\"custody_body_digest\":\"{}\",\"reservation_body_digest\":\"{}\",\"effect_body_digest\":\"{}\",\"anchor_ref\":\"{}\",\"replay_combined_digest\":\"{}\"}}\n",
        json_escape(world_id),
        r1.replayed_records,
        cust_rec.record.body.to_hex(),
        resv_rec.record.body.to_hex(),
        eff_rec.record.body.to_hex(),
        r1.anchor_ref.as_digest().to_hex(),
        r1.combined_digest.to_hex(),
    );

    if !omit_output {
        if let Some(parent) = out_full.parent()
            && let Err(e) = fs::create_dir_all(parent)
        {
            return (
                5,
                String::new(),
                format!("failed to create replay dir: {e}\n"),
            );
        }
        if let Err(e) = fs::write(&out_full, receipt.as_bytes()) {
            return (
                5,
                String::new(),
                format!("failed to write ledger replay receipt '{}': {e}\n", out_rel),
            );
        }
    }

    (0, receipt, String::new())
}

// ============================================================================
// Negative & Hard-Rule Probes (`152`, `153`, `340`, `325`)
// ============================================================================

fn step_refuse_152() -> (i32, String, String) {
    let non_bariatric = [
        RetortConfig::default_cold(false),
        RetortConfig::default_cold(false),
    ];
    let jobs = [CremationJob::bariatric("BAR-PLANTED-152", 0)];
    match solve_two_retort_hot_loading(non_bariatric, &jobs) {
        Err(OpsError::Refusal(r)) => refusal_json_and_err(
            r.code,
            r.name,
            i32::from(r.exit_code),
            r.fix,
            "\"probe\":\"bariatric_on_standard_retort\"",
            &r.detail,
        ),
        other => (
            8,
            format!("{{\"ok\":false,\"unexpected\":\"{other:?}\"}}\n"),
            format!("expected FDCARE-REF-152 CapabilityMismatch, got {other:?}\n"),
        ),
    }
}

fn step_refuse_153() -> (i32, String, String) {
    let cases = match (
        TradeCase::new("A", usd(25), usd(55)),
        TradeCase::new("B", usd(25), usd(70)),
    ) {
        (Ok(a), Ok(b)) => [a, b],
        _ => {
            return (
                8,
                String::new(),
                "failed to build KA-DC-31 cases\n".to_owned(),
            );
        }
    };
    match solve_trade_routing_exact(
        &cases,
        TradeCapacity {
            internal_slots: 0,
            trade_slots: 1,
        },
    ) {
        Ok(TradeOutcome::Infeasible(w)) => refusal_json_and_err(
            w.refusal.code,
            w.refusal.name,
            i32::from(w.refusal.exit_code),
            w.refusal.fix,
            &format!(
                "\"slot_deficit\":{},\"cases_demanded\":{},\"total_capacity\":{}",
                w.slot_deficit,
                w.cases_demanded,
                w.internal_slots_available + w.trade_slots_available
            ),
            &w.refusal.detail,
        ),
        other => (
            8,
            format!("{{\"ok\":false,\"unexpected\":\"{other:?}\"}}\n"),
            format!("expected FDCARE-REF-153 InfeasibleItinerary, got {other:?}\n"),
        ),
    }
}

fn step_refuse_340(repo_root: &Path, world_id: &str) -> (i32, String, String) {
    let engine = match load_live_authz_engine(repo_root) {
        Ok(e) => e,
        Err(detail) => {
            return refusal_json_and_err(
                526,
                "RegistryIntegrity",
                8,
                "repair reserved_acts.toml",
                "",
                &detail,
            );
        }
    };
    let world_instance = match WorldInstance::mint(world_id) {
        Ok(w) => w,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "valid world id",
                "",
                &e.to_string(),
            );
        }
    };
    let effect = AgentEffect {
        effect_id: Digest32::blake3(b"wp14-m0:agent-reserved-act-probe:DispositionReleased"),
        world: WorldRef::new(WorldKind::Sim, world_instance),
        action_class: AgentActionClass::R1,
        intent: "attempt-DispositionReleased".to_owned(),
        subject: SubjectId::Unit(RemainsUnitId::mint(1)),
        packet_digest: Digest32::blake3(b"wp14-m0:probe-packet"),
    };
    let mut sink = VecAuthzTraceSink::new();
    match engine.refuse_agent_reserved_act(
        &effect,
        "DispositionReleased",
        "US-TX",
        Some("retort"),
        &mut sink,
    ) {
        Err(refusal) => refusal_json_and_err(
            refusal.code(),
            "ReservedActByAgent",
            i32::from(refusal.exit_code()),
            &refusal.fix(),
            "\"act_id\":\"DispositionReleased\",\"stage\":\"retort\"",
            &refusal.to_string(),
        ),
        Ok(()) => (
            8,
            "{\"ok\":false,\"unexpected\":\"reserved act allowed\"}\n".to_owned(),
            "expected FDCARE-REF-340 ReservedActByAgent\n".to_owned(),
        ),
    }
}

fn step_refuse_325(repo_root: &Path) -> (i32, String, String) {
    let sealer_bin = match resolve_or_build_fdcare_sealer_bin(repo_root) {
        Ok(p) => p,
        Err(detail) => {
            return (
                5,
                String::new(),
                format!("wp14-m0 refuse-325 failed to resolve `{SEALER_BIN_NAME}`: {detail}\n"),
            );
        }
    };
    let output = match Command::new(&sealer_bin)
        .current_dir(repo_root)
        .args([
            "decedent-gen",
            "--world-id",
            "real-prod-001",
            "--seed",
            "51",
            "--count",
            "1",
        ])
        .output()
    {
        Ok(o) => o,
        Err(e) => {
            return (
                5,
                String::new(),
                format!("failed to spawn `{}`: {e}\n", sealer_bin.display()),
            );
        }
    };
    let code = output.status.code().unwrap_or(5);
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (code, stdout, stderr)
}
