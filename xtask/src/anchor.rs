//! Operator git-anchor push driver, local bare-repo stand-in shim, doctor fixture runner,
//! and `e2e:anchor` (`GATE-ANCHOR-01`) execution library (plan §10.6–§10.7, §12.4–§12.6,
//! ADR-FCST-07, OPEN-LEDGER-1; BD-032).
//!
//! # Hard safety rules
//!
//! - `#![forbid(unsafe_code)]`, zero network remotes in tests/e2e: `xtask anchor push`
//!   refuses every `http://`, `https://`, `ssh://`, `git://`, or `user@host:` remote URL
//!   and writes strictly to a verified local bare repository inside an isolated temp/sandbox
//!   directory (never the workspace's own `.git` repository).
//! - Every anchor binds to real BD-031 committed ledger heads obtained from
//!   `LedgerReader::snapshot_anchor` — never a made-up digest.
//! - The local bare-repo stand-in shim explicitly labels every minted receipt as
//!   `SimWitness` (`AcceptedTimeSource::SimShimReceiveEvent`); real remote verification is
//!   an operator step recorded in `gate_records/GATE-ANCHOR-01.toml`.

#![forbid(unsafe_code)]

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::{AnchorRef, Digest32, WorldKind};
use fdcare_core::time::{DcInstant, Interval};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::ledger::{
    Anchor, AppendRequest, CellId, InMemoryFaultStore, LedgerReader, LedgerWriter, NoopTraceSink,
    RecordKind, RecordTime, RegistrationPayload,
};
use fdcare_ledger::witness::{
    AcceptedTimeSource, AnchorFreshness, BatchEligibility, BatchWitnessAssessment, CutoffSpec,
    GitAnchorMintInput, GitAnchorToken, NullWitnessTraceSink, RegistrationBatchCommitment,
    VecWitnessTraceSink, WitnessReceipt, WitnessReceiptId, WitnessVerifierKey, WitnessedState,
    assess_batch_eligibility, canonicalize_anchor, evaluate_gate_anchor_01,
    high_water_witness_for_receipt, verify_witness_receipt, verify_witness_receipt_against_ledger,
};

use crate::refusals::resolve_or_build_fdcare_bin;

/// Canonical logical remote URI recorded in `e2e:anchor` stand-in tokens (deterministic across
/// runs; physical `git push` targets the isolated local bare repo inside the sandbox).
pub const SIM_STANDIN_REMOTE_URI: &str = "local-bare-standin/anchors.git";

/// Canonical git ref pushed by M0 anchor commits.
pub const ANCHOR_GIT_REF: &str = "refs/heads/anchors";

/// Deterministic audit-only commit timestamp used for git anchor commits in tests/e2e.
/// Recorded for forensics only — NEVER used for witness accepted-time bounds or eligibility.
const DETERMINISTIC_GIT_DATE: &str = "1700000000 +0000";
const DETERMINISTIC_GIT_DATE_US: i64 = 1_700_000_000_000_000;

static ANCHOR_SCRATCH_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Result of pushing a real BD-031 anchor commit to a local bare git repository stand-in.
#[derive(Clone, Debug)]
pub struct LocalAnchorPushResult {
    pub batch_id: String,
    pub body_digest: Digest32,
    pub anchor: Anchor,
    pub anchor_ref: AnchorRef,
    pub commit_oid: String,
    pub receipt: WitnessReceipt,
    pub receipt_id: WitnessReceiptId,
    pub witness_label: &'static str,
    pub payload_text: String,
}

/// Deterministic verifier key used by the local bare-repo stand-in shim (never a real secret).
#[must_use]
pub fn sim_shim_verifier_key() -> WitnessVerifierKey {
    WitnessVerifierKey::derive_deterministic_for_sim(
        "m0-sim-shim-anchor-key",
        b"franken-deathcare-bd032-sim-shim-v1",
    )
}

/// Build a real multi-cell BD-031 ledger (`CELL-TAPE` -> `CELL-CLAIM` -> `CELL-FCST`) and
/// snapshot its live dependency-closed [`Anchor`] via [`LedgerReader::snapshot_anchor`].
pub fn build_real_ledger_for_batch(
    world: WorldKind,
    batch_id: &str,
) -> Result<
    (
        InMemoryFaultStore,
        LedgerReader,
        Anchor,
        RegistrationBatchCommitment,
    ),
    String,
> {
    let mut store = InMemoryFaultStore::new(b"xtask-anchor-bd031-real-ledger-v1");
    let mut ledger_sink = NoopTraceSink;
    let rtime = |us: i64| {
        RecordTime::new(us, "sim_virtual_clock", 0)
            .map_err(|e| format!("failed to build RecordTime: {e}"))
    };

    // 1. CELL-TAPE seq 0
    let mut tape_w = LedgerWriter::open(&mut store, world, CellId::Tape, 1, &mut ledger_sink)
        .map_err(|e| format!("open CELL-TAPE failed: {e}"))?;
    tape_w
        .append(
            &mut store,
            AppendRequest {
                world,
                kind: RecordKind::TapeEntry,
                body_bytes: format!("tape:wonder:2026-01:batch={batch_id}").into_bytes(),
                deps: Vec::new(),
                recorded: rtime(1_000_000)?,
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(0),
            },
            &mut ledger_sink,
        )
        .map_err(|e| format!("append CELL-TAPE seq 0 failed: {e}"))?;
    tape_w
        .close(&mut store)
        .map_err(|e| format!("close CELL-TAPE failed: {e}"))?;

    // 2. CELL-CLAIM seq 0 depending on (CELL-TAPE, 0)
    let mut claim_w = LedgerWriter::open(&mut store, world, CellId::Claim, 1, &mut ledger_sink)
        .map_err(|e| format!("open CELL-CLAIM failed: {e}"))?;
    claim_w
        .append(
            &mut store,
            AppendRequest {
                world,
                kind: RecordKind::ClaimCommit,
                body_bytes: format!("claim:tx-mortality-v1:batch={batch_id}").into_bytes(),
                deps: vec![(CellId::Tape, 0)],
                recorded: rtime(1_500_000)?,
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(0),
            },
            &mut ledger_sink,
        )
        .map_err(|e| format!("append CELL-CLAIM seq 0 failed: {e}"))?;
    claim_w
        .close(&mut store)
        .map_err(|e| format!("close CELL-CLAIM failed: {e}"))?;

    let reader = LedgerReader::new(world);
    let info_anchor = reader
        .snapshot_anchor(&mut store, &[CellId::Tape, CellId::Claim], &mut ledger_sink)
        .map_err(|e| format!("snapshot info anchor failed: {e}"))?;
    let info_anchor_ref = info_anchor
        .to_anchor_ref()
        .map_err(|e| format!("encode info anchor_ref failed: {e}"))?;

    // 3. CELL-FCST seq 0 depending on (CELL-CLAIM, 0)
    let mut fcst_w = LedgerWriter::open(&mut store, world, CellId::Forecast, 1, &mut ledger_sink)
        .map_err(|e| format!("open CELL-FCST failed: {e}"))?;
    let reg = RegistrationPayload {
        forecast_id: format!("FCST-{batch_id}"),
        question_id: format!("Q-{batch_id}"),
        author_principal: "model:demand-tx:v1".to_owned(),
        registered_at_us: 2_000_000,
        availability_cutoff_lo_us: 5_000_000,
        prediction_digest: Digest32::blake3(b"quantiles:p10-p50-p90"),
        amends_forecast_id: None,
    };
    let reg_bytes = reg
        .to_canonical_bytes()
        .map_err(|e| format!("encode RegistrationPayload failed: {e}"))?;
    fcst_w
        .append(
            &mut store,
            AppendRequest {
                world,
                kind: RecordKind::Registration,
                body_bytes: reg_bytes,
                deps: vec![(CellId::Claim, 0)],
                recorded: rtime(2_000_000)?,
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(0),
            },
            &mut ledger_sink,
        )
        .map_err(|e| format!("append CELL-FCST seq 0 failed: {e}"))?;
    fcst_w
        .close(&mut store)
        .map_err(|e| format!("close CELL-FCST failed: {e}"))?;

    // Real dependency-closed anchor from BD-031 `LedgerReader::snapshot_anchor`.
    let anchor = reader
        .snapshot_anchor(
            &mut store,
            &[CellId::Forecast, CellId::Claim, CellId::Tape],
            &mut ledger_sink,
        )
        .map_err(|e| format!("snapshot 3-cell BD-031 anchor failed: {e}"))?;

    let batch = RegistrationBatchCommitment {
        batch_id: batch_id.to_owned(),
        world,
        slot_digest: Digest32::blake3(b"slot:wonder:tx:2026-01"),
        baseline_digest: Digest32::blake3(b"baseline:seasonal-naive:v1"),
        info_anchor_ref,
        distribution_digest: Digest32::blake3(b"quantiles:p10-p50-p90"),
        resolver_digest: Digest32::blake3(b"resolver:wonder-first-capture:v1"),
    };

    Ok((store, reader, anchor, batch))
}

/// Refuse any network git remote URL — `xtask anchor push` in M0/tests pushes strictly to
/// an isolated local bare repository directory.
pub fn reject_network_remote_url(raw: &str) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("bare remote path must not be empty".to_owned());
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("ssh://")
        || lower.starts_with("git://")
        || lower.starts_with("ftp://")
        || (!trimmed.starts_with('/')
            && !trimmed.starts_with('.')
            && trimmed.contains('@')
            && trimmed.contains(':'))
    {
        return Err(format!(
            "refused network remote '{trimmed}': M0 automated anchor pushes target isolated local bare repositories only (never push to a real remote)"
        ));
    }
    Ok(())
}

/// Initialize a fresh local bare git repository inside `bare_dir`.
pub fn init_local_bare_repo(bare_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(bare_dir)
        .map_err(|e| format!("failed to create bare repo dir {}: {e}", bare_dir.display()))?;
    run_git_isolated(
        bare_dir,
        &[
            "-c",
            "init.defaultBranch=anchors",
            "init",
            "--bare",
            "--quiet",
        ],
    )?;
    verify_is_local_bare_repo(bare_dir)
}

fn verify_is_local_bare_repo(bare_dir: &Path) -> Result<(), String> {
    let out = run_git_isolated(bare_dir, &["rev-parse", "--is-bare-repository"])?;
    if out.trim() != "true" {
        return Err(format!(
            "'{}' is not a bare git repository (rev-parse returned '{}')",
            bare_dir.display(),
            out.trim()
        ));
    }
    Ok(())
}

/// Commit the canonical BD-031 anchor payload in an isolated working repo under `work_dir`,
/// push it to `bare_dir` (`refs/heads/anchors`), verify the pushed commit object directly
/// from `bare_dir`, and mint a `SimWitness`-labeled [`WitnessReceipt`].
#[allow(clippy::too_many_arguments)]
pub fn push_anchor_to_local_bare_standin(
    bare_dir: &Path,
    work_dir: &Path,
    batch: &RegistrationBatchCommitment,
    anchor: &Anchor,
    prior_us: i64,
    received_us: i64,
    key: &WitnessVerifierKey,
    logical_remote_uri: &str,
) -> Result<LocalAnchorPushResult, String> {
    reject_network_remote_url(&bare_dir.display().to_string())?;
    verify_is_local_bare_repo(bare_dir)?;

    let canonical_anchor =
        canonicalize_anchor(anchor).map_err(|e| format!("invalid anchor: {e}"))?;
    let anchor_ref = canonical_anchor
        .to_anchor_ref()
        .map_err(|e| format!("anchor_ref failed: {e}"))?;
    let body_digest = batch
        .body_digest()
        .map_err(|e| format!("batch body_digest failed: {e}"))?;
    let payload_text = batch
        .render_anchor_payload(&canonical_anchor)
        .map_err(|e| format!("render_anchor_payload failed: {e}"))?;

    fs::create_dir_all(work_dir)
        .map_err(|e| format!("failed to create work dir {}: {e}", work_dir.display()))?;
    run_git_isolated(
        work_dir,
        &["-c", "init.defaultBranch=anchors", "init", "--quiet"],
    )?;

    let payload_file = work_dir.join("anchor.toml");
    fs::write(&payload_file, payload_text.as_bytes()).map_err(|e| {
        format!(
            "failed to write anchor payload {}: {e}",
            payload_file.display()
        )
    })?;

    run_git_isolated(work_dir, &["add", "anchor.toml"])?;
    let commit_msg = format!(
        "anchor: {} body={} anchor={}",
        batch.batch_id,
        body_digest.to_hex(),
        anchor_ref.as_digest().to_hex()
    );
    run_git_isolated(
        work_dir,
        &[
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.filemode=false",
            "commit",
            "--quiet",
            "-m",
            &commit_msg,
        ],
    )?;

    let bare_abs = fs::canonicalize(bare_dir)
        .map_err(|e| format!("canonicalize bare dir {}: {e}", bare_dir.display()))?;
    let bare_str = bare_abs.to_string_lossy().into_owned();
    run_git_isolated(
        work_dir,
        &[
            "push",
            "--quiet",
            "--force",
            &bare_str,
            &format!("HEAD:{ANCHOR_GIT_REF}"),
        ],
    )?;

    // Independent receipt-time shim verifies the pushed commit directly inside the bare repo.
    let commit_oid = run_git_isolated(&bare_abs, &["rev-parse", ANCHOR_GIT_REF])?
        .trim()
        .to_owned();
    let pushed_blob = run_git_isolated(&bare_abs, &["show", &format!("{commit_oid}:anchor.toml")])?;
    if pushed_blob != payload_text {
        return Err(format!(
            "pushed commit {commit_oid} anchor.toml content diverged from canonical BD-031 payload"
        ));
    }

    let token = GitAnchorToken::mint_attested(
        key,
        GitAnchorMintInput {
            remote_url: logical_remote_uri.to_owned(),
            ref_name: ANCHOR_GIT_REF.to_owned(),
            commit_oid: commit_oid.clone(),
            batch_body: body_digest,
            anchor_ref,
            prior_remote_accepted: DcInstant::from_micros(prior_us),
            remote_received_at: DcInstant::from_micros(received_us),
            accepted_source: AcceptedTimeSource::SimShimReceiveEvent,
            commit_author_time: Some(DcInstant::from_micros(DETERMINISTIC_GIT_DATE_US)),
            commit_committer_time: Some(DcInstant::from_micros(DETERMINISTIC_GIT_DATE_US)),
        },
    )
    .map_err(|e| format!("failed to mint SimShimReceiveEvent GitAnchorToken: {e}"))?;

    let receipt =
        WitnessReceipt::from_git_anchor_token(body_digest, canonical_anchor.clone(), &token)
            .map_err(|e| format!("failed to build WitnessReceipt: {e}"))?;

    // Verify canonical FMT-WITNESS-1 round-trip immediately.
    let encoded = receipt
        .to_canonical_bytes()
        .map_err(|e| format!("FMT-WITNESS-1 encode failed: {e}"))?;
    let decoded = WitnessReceipt::decode_canonical(&encoded)
        .map_err(|e| format!("FMT-WITNESS-1 decode failed: {e}"))?;
    if decoded != receipt {
        return Err("FMT-WITNESS-1 round-trip inequality after push".to_owned());
    }
    let receipt_id = receipt
        .receipt_id()
        .map_err(|e| format!("receipt_id computation failed: {e}"))?;

    Ok(LocalAnchorPushResult {
        batch_id: batch.batch_id.clone(),
        body_digest,
        anchor: canonical_anchor,
        anchor_ref,
        commit_oid,
        receipt,
        receipt_id,
        witness_label: "SimWitness",
        payload_text,
    })
}

fn run_git_isolated(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_AUTHOR_NAME", "fdcare-anchor-operator")
        .env("GIT_AUTHOR_EMAIL", "anchor-operator@example.invalid")
        .env("GIT_COMMITTER_NAME", "fdcare-anchor-operator")
        .env("GIT_COMMITTER_EMAIL", "anchor-operator@example.invalid")
        .env("GIT_AUTHOR_DATE", DETERMINISTIC_GIT_DATE)
        .env("GIT_COMMITTER_DATE", DETERMINISTIC_GIT_DATE)
        .env("TZ", "UTC");

    // Scrub credential helpers / SSH agent so git never reaches out over the network.
    for var in [
        "GIT_ASKPASS",
        "SSH_ASKPASS",
        "GIT_SSH",
        "GIT_SSH_COMMAND",
        "SSH_AUTH_SOCK",
        "GH_TOKEN",
        "GITHUB_TOKEN",
    ] {
        cmd.env_remove(var);
    }

    let out = cmd
        .output()
        .map_err(|e| format!("failed to spawn git {args:?} in {}: {e}", cwd.display()))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "git {args:?} in {} exited with {}: {}",
            cwd.display(),
            out.status,
            stderr.trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

// ============================================================================
// CLI Entry Points (`xtask anchor ...`)
// ============================================================================

/// RAII cleanup guard for tiny local bare/working git fixtures so nested `.git`
/// directories are never left inside the repository checkout (which would block `rch` sync).
pub(crate) struct AnchorScratchGuard(pub(crate) PathBuf);

impl Drop for AnchorScratchGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Execute `xtask anchor ...` standalone using an isolated temp scratch directory cleaned up on exit.
pub fn execute_anchor_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let seq = ANCHOR_SCRATCH_COUNTER.fetch_add(1, Ordering::Relaxed);
    let scratch = AnchorScratchGuard(
        std::env::temp_dir().join(format!("fdcare-xtask-anchor-{}-{seq}", std::process::id())),
    );
    execute_anchor_subcommand_in_sandbox(args, repo_root, &scratch.0)
}

/// Execute `xtask anchor ...` inside an isolated `sandbox_dir` (called by `xtask e2e anchor`).
pub fn execute_anchor_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    sandbox_dir: &Path,
) -> (i32, String, String) {
    let Some(sub) = args.first().map(String::as_str) else {
        return (2, String::new(), anchor_usage());
    };
    match sub {
        "-h" | "--help" | "help" => (0, anchor_usage(), String::new()),
        "push" => handle_push(&args[1..], sandbox_dir),
        "e2e-fixture" => handle_e2e_fixture(&args[1..], repo_root, sandbox_dir),
        other => (
            2,
            String::new(),
            format!(
                "unknown `xtask anchor` subcommand '{other}'\n{}",
                anchor_usage()
            ),
        ),
    }
}

#[must_use]
pub fn anchor_usage() -> String {
    "Usage:\n  \
       xtask anchor push --bare-remote <local-bare-dir> --batch-id <id> --prior-us <i64> --received-us <i64> --cutoff-us <i64> [--release-us <i64>] [--world shadow|replay|sim] [--out-receipt <file>] [--json]\n  \
       xtask anchor e2e-fixture <eligible-push|early-release|delayed-pull|tampered-token|overlapping-interval|host-date-only|tampered-receipt|stale-anchor|wrong-head|doctor-clean|doctor-writable|gate-audit> [--json]\n"
        .to_owned()
}

fn handle_push(args: &[String], sandbox_dir: &Path) -> (i32, String, String) {
    let mut bare_remote: Option<String> = None;
    let mut batch_id = "operator-batch-01".to_owned();
    let mut prior_us: i64 = 4_000_000;
    let mut received_us: i64 = 4_500_000;
    let mut cutoff_us: i64 = 5_000_000;
    let mut release_us: Option<i64> = None;
    let mut world = WorldKind::Shadow;
    let mut out_receipt: Option<PathBuf> = None;
    let mut json_mode = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--bare-remote" if i + 1 < args.len() => {
                bare_remote = Some(args[i + 1].clone());
                i += 2;
            }
            "--batch-id" if i + 1 < args.len() => {
                batch_id = args[i + 1].clone();
                i += 2;
            }
            "--prior-us" if i + 1 < args.len() => match args[i + 1].parse::<i64>() {
                Ok(v) => {
                    prior_us = v;
                    i += 2;
                }
                Err(_) => return (2, String::new(), "invalid --prior-us i64\n".to_owned()),
            },
            "--received-us" if i + 1 < args.len() => match args[i + 1].parse::<i64>() {
                Ok(v) => {
                    received_us = v;
                    i += 2;
                }
                Err(_) => return (2, String::new(), "invalid --received-us i64\n".to_owned()),
            },
            "--cutoff-us" if i + 1 < args.len() => match args[i + 1].parse::<i64>() {
                Ok(v) => {
                    cutoff_us = v;
                    i += 2;
                }
                Err(_) => return (2, String::new(), "invalid --cutoff-us i64\n".to_owned()),
            },
            "--release-us" if i + 1 < args.len() => match args[i + 1].parse::<i64>() {
                Ok(v) => {
                    release_us = Some(v);
                    i += 2;
                }
                Err(_) => return (2, String::new(), "invalid --release-us i64\n".to_owned()),
            },
            "--world" if i + 1 < args.len() => {
                world = match args[i + 1].to_ascii_lowercase().as_str() {
                    "sim" => WorldKind::Sim,
                    "replay" => WorldKind::Replay,
                    "shadow" => WorldKind::Shadow,
                    "real" => WorldKind::Real,
                    other => {
                        return (
                            2,
                            String::new(),
                            format!("unknown --world '{other}' (expected sim|replay|shadow)\n"),
                        );
                    }
                };
                i += 2;
            }
            "--out-receipt" if i + 1 < args.len() => {
                out_receipt = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--json" => {
                json_mode = true;
                i += 1;
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!("unknown or incomplete flag '{other}'\n{}", anchor_usage()),
                );
            }
        }
    }

    if world == WorldKind::Real {
        let fix = "`fdcare world list` (Real deployment lane is closed through M4)";
        let body = format!(
            "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-325\",\"exit_code\":7,\"refusal_fix\":\"{}\"}}\n",
            escape_json(fix)
        );
        return (
            7,
            body,
            format!("FDCARE-REF-325 Real closed (exit 7): {fix}\n"),
        );
    }

    let Some(bare_raw) = bare_remote else {
        return (
            2,
            String::new(),
            "missing `--bare-remote <local-bare-dir>`\n".to_owned(),
        );
    };
    if let Err(msg) = reject_network_remote_url(&bare_raw) {
        let fix = "re-anchor; the batch stays gate-ineligible (pass a local bare git repo path, never a network remote in M0 tests)";
        let body = format!(
            "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-239\",\"exit_code\":8,\"refusal_fix\":\"{}\",\"detail\":\"{}\"}}\n",
            escape_json(fix),
            escape_json(&msg)
        );
        return (
            8,
            body,
            format!("FDCARE-REF-239 WitnessInvalid (exit 8): {msg}\n"),
        );
    }

    let bare_path = PathBuf::from(&bare_raw);
    let (mut store, reader, anchor, batch) = match build_real_ledger_for_batch(world, &batch_id) {
        Ok(v) => v,
        Err(e) => return (5, String::new(), format!("ledger setup error: {e}\n")),
    };

    let work_dir = sandbox_dir.join(format!("push-work-{batch_id}"));
    let key = sim_shim_verifier_key();
    let pushed = match push_anchor_to_local_bare_standin(
        &bare_path,
        &work_dir,
        &batch,
        &anchor,
        prior_us,
        received_us,
        &key,
        SIM_STANDIN_REMOTE_URI,
    ) {
        Ok(r) => r,
        Err(e) => {
            let fix = "re-anchor; the batch stays gate-ineligible";
            let body = format!(
                "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-239\",\"exit_code\":8,\"refusal_fix\":\"{}\",\"detail\":\"{}\"}}\n",
                escape_json(fix),
                escape_json(&e)
            );
            return (
                8,
                body,
                format!("FDCARE-REF-239 WitnessInvalid (exit 8): {e}\n"),
            );
        }
    };

    let mut ledger_sink = NoopTraceSink;
    let mut witness_sink = NullWitnessTraceSink;
    if let Err(e) = verify_witness_receipt_against_ledger(
        &reader,
        &mut store,
        &pushed.receipt,
        pushed.body_digest,
        AnchorFreshness::RequireCurrentHead,
        &[],
        &key,
        true,
        &mut ledger_sink,
        &mut witness_sink,
    ) {
        let body = format!(
            "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{}\",\"exit_code\":{},\"refusal_fix\":\"{}\"}}\n",
            e.code(),
            e.exit_code(),
            escape_json(&e.fix())
        );
        return (i32::from(e.exit_code()), body, format!("{e}\n"));
    }

    if let Some(out_path) = out_receipt {
        if let Some(parent) = out_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        match pushed.receipt.to_canonical_bytes() {
            Ok(bytes) => {
                if let Err(e) = fs::write(&out_path, bytes) {
                    return (
                        5,
                        String::new(),
                        format!("failed to write receipt {}: {e}\n", out_path.display()),
                    );
                }
            }
            Err(e) => return (8, String::new(), format!("{e}\n")),
        }
    }

    let assessment = match assess_batch_eligibility(
        &batch,
        CutoffSpec::Availability {
            lower_bound: Some(DcInstant::from_micros(cutoff_us)),
        },
        release_us.map(DcInstant::from_micros),
        Some(&pushed.receipt),
        Some(&anchor),
        &key,
        true,
        &mut witness_sink,
    ) {
        Ok(a) => a,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };

    let json = render_assessment_json(
        "push",
        &pushed.commit_oid,
        pushed.witness_label,
        &assessment,
        true,
    );
    if json_mode {
        (0, format!("{json}\n"), String::new())
    } else {
        (
            0,
            format!(
                "anchor push ok batch={} commit={} witness={} eligible={}\n",
                pushed.batch_id,
                pushed.commit_oid,
                pushed.witness_label,
                assessment.eligibility.is_eligible()
            ),
            String::new(),
        )
    }
}

fn handle_e2e_fixture(
    args: &[String],
    repo_root: &Path,
    sandbox_dir: &Path,
) -> (i32, String, String) {
    let Some(fixture) = args.first().map(String::as_str) else {
        return (
            2,
            String::new(),
            format!("missing fixture name\n{}", anchor_usage()),
        );
    };
    let key = sim_shim_verifier_key();
    let mut ledger_sink = NoopTraceSink;
    let mut witness_sink = VecWitnessTraceSink::default();

    let cutoff = CutoffSpec::Availability {
        lower_bound: Some(DcInstant::from_micros(5_000_000)),
    };

    match fixture {
        "eligible-push" => {
            let (mut store, reader, anchor, batch) =
                match build_real_ledger_for_batch(WorldKind::Shadow, "e2e-eligible-01") {
                    Ok(v) => v,
                    Err(e) => return (5, String::new(), format!("{e}\n")),
                };
            let bare_dir = sandbox_dir.join("bare-eligible.git");
            let work_dir = sandbox_dir.join("work-eligible");
            if let Err(e) = init_local_bare_repo(&bare_dir) {
                return (5, String::new(), format!("{e}\n"));
            }
            let pushed = match push_anchor_to_local_bare_standin(
                &bare_dir,
                &work_dir,
                &batch,
                &anchor,
                4_000_000,
                4_500_000,
                &key,
                SIM_STANDIN_REMOTE_URI,
            ) {
                Ok(v) => v,
                Err(e) => return (8, String::new(), format!("{e}\n")),
            };
            if let Err(e) = verify_witness_receipt_against_ledger(
                &reader,
                &mut store,
                &pushed.receipt,
                pushed.body_digest,
                AnchorFreshness::RequireCurrentHead,
                &[],
                &key,
                true,
                &mut ledger_sink,
                &mut witness_sink,
            ) {
                return (i32::from(e.exit_code()), String::new(), format!("{e}\n"));
            }
            let assessed = match assess_batch_eligibility(
                &batch,
                cutoff,
                None,
                Some(&pushed.receipt),
                Some(&anchor),
                &key,
                true,
                &mut witness_sink,
            ) {
                Ok(a) => a,
                Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
            };
            let json = render_assessment_json(
                "eligible-push",
                &pushed.commit_oid,
                pushed.witness_label,
                &assessed,
                true,
            );
            (0, format!("{json}\n"), String::new())
        }
        "early-release" => run_descriptive_push_fixture(
            "early-release",
            "e2e-early-release",
            sandbox_dir,
            &key,
            4_000_000,
            4_500_000,
            cutoff,
            Some(DcInstant::from_micros(4_200_000)),
        ),
        "delayed-pull" => run_descriptive_push_fixture(
            "delayed-pull",
            "e2e-delayed-pull",
            sandbox_dir,
            &key,
            5_100_000,
            5_500_000,
            cutoff,
            None,
        ),
        "overlapping-interval" => run_descriptive_push_fixture(
            "overlapping-interval",
            "e2e-overlapping-interval",
            sandbox_dir,
            &key,
            4_500_000,
            5_500_000,
            cutoff,
            None,
        ),
        "tampered-token" => {
            let (_store, _reader, anchor, batch) =
                match build_real_ledger_for_batch(WorldKind::Shadow, "e2e-tampered-token") {
                    Ok(v) => v,
                    Err(e) => return (5, String::new(), format!("{e}\n")),
                };
            let bare_dir = sandbox_dir.join("bare-tampered-token.git");
            let work_dir = sandbox_dir.join("work-tampered-token");
            if let Err(e) = init_local_bare_repo(&bare_dir) {
                return (5, String::new(), format!("{e}\n"));
            }
            let mut pushed = match push_anchor_to_local_bare_standin(
                &bare_dir,
                &work_dir,
                &batch,
                &anchor,
                4_000_000,
                4_500_000,
                &key,
                SIM_STANDIN_REMOTE_URI,
            ) {
                Ok(v) => v,
                Err(e) => return (8, String::new(), format!("{e}\n")),
            };
            // Planted defect: flip a byte inside `receipt.token`.
            pushed.receipt.token[24] ^= 0x01;
            let assessed = match assess_batch_eligibility(
                &batch,
                cutoff,
                None,
                Some(&pushed.receipt),
                Some(&anchor),
                &key,
                true,
                &mut witness_sink,
            ) {
                Ok(a) => a,
                Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
            };
            let json = render_assessment_json(
                "tampered-token",
                &pushed.commit_oid,
                pushed.witness_label,
                &assessed,
                false,
            );
            let fix = match &assessed.eligibility {
                BatchEligibility::Descriptive { fix, .. } => fix.clone(),
                _ => "unexpected eligible on tampered token".to_owned(),
            };
            (
                8,
                format!("{json}\n"),
                format!("FDCARE-REF-239 WitnessInvalid (exit 8): {fix}\n"),
            )
        }
        "host-date-only" => {
            let (_store, _reader, anchor, batch) =
                match build_real_ledger_for_batch(WorldKind::Shadow, "e2e-host-date-only") {
                    Ok(v) => v,
                    Err(e) => return (5, String::new(), format!("{e}\n")),
                };
            let body = batch.body_digest().expect("body");
            let anchor_ref = canonicalize_anchor(&anchor)
                .expect("canonical")
                .to_anchor_ref()
                .expect("anchor_ref");
            let bad_tok = GitAnchorToken::build_host_date_only_fixture(
                &key,
                GitAnchorMintInput {
                    remote_url: SIM_STANDIN_REMOTE_URI.to_owned(),
                    ref_name: ANCHOR_GIT_REF.to_owned(),
                    commit_oid: "cccccccccccccccccccccccccccccccccccccccc".to_owned(),
                    batch_body: body,
                    anchor_ref,
                    prior_remote_accepted: DcInstant::from_micros(3_000_000),
                    remote_received_at: DcInstant::from_micros(3_500_000),
                    accepted_source: AcceptedTimeSource::HostCommitDateOnly,
                    commit_author_time: Some(DcInstant::from_micros(3_000_000)),
                    commit_committer_time: Some(DcInstant::from_micros(3_000_000)),
                },
            )
            .expect("host-date-only fixture");
            let receipt = WitnessReceipt::from_git_anchor_token(body, anchor.clone(), &bad_tok)
                .expect("receipt");
            let assessed = assess_batch_eligibility(
                &batch,
                cutoff,
                None,
                Some(&receipt),
                Some(&anchor),
                &key,
                true,
                &mut witness_sink,
            )
            .expect("assess");
            let json = render_assessment_json(
                "host-date-only",
                "cccccccccccccccccccccccccccccccccccccccc",
                "HostDateOnly",
                &assessed,
                false,
            );
            let fix = match &assessed.eligibility {
                BatchEligibility::Descriptive { fix, .. } => fix.clone(),
                _ => "unexpected eligible".to_owned(),
            };
            (
                8,
                format!("{json}\n"),
                format!("FDCARE-REF-239 WitnessInvalid (exit 8): {fix}\n"),
            )
        }
        "tampered-receipt" => {
            let (_store, _reader, anchor, batch) =
                match build_real_ledger_for_batch(WorldKind::Shadow, "e2e-tampered-receipt") {
                    Ok(v) => v,
                    Err(e) => return (5, String::new(), format!("{e}\n")),
                };
            let bare_dir = sandbox_dir.join("bare-tampered-receipt.git");
            let work_dir = sandbox_dir.join("work-tampered-receipt");
            if let Err(e) = init_local_bare_repo(&bare_dir) {
                return (5, String::new(), format!("{e}\n"));
            }
            let mut pushed = match push_anchor_to_local_bare_standin(
                &bare_dir,
                &work_dir,
                &batch,
                &anchor,
                4_000_000,
                4_500_000,
                &key,
                SIM_STANDIN_REMOTE_URI,
            ) {
                Ok(v) => v,
                Err(e) => return (8, String::new(), format!("{e}\n")),
            };
            // Planted defect: tamper receipt.accepted upper bound after push.
            pushed.receipt.accepted = Interval::new(
                DcInstant::from_micros(4_000_000),
                DcInstant::from_micros(4_499_999),
            )
            .expect("interval");
            let err = verify_witness_receipt(
                &pushed.receipt,
                pushed.body_digest,
                Some(&anchor),
                &key,
                true,
                &mut witness_sink,
            )
            .expect_err("tampered receipt must refuse 239");
            let json = format!(
                "{{\"ok\":false,\"fixture\":\"tampered-receipt\",\"batch_id\":\"{}\",\"commit_oid\":\"{}\",\"witness_mode\":\"{}\",\"eligible\":false,\"refusal_code\":\"FDCARE-REF-{}\",\"exit_code\":{},\"refusal_fix\":\"{}\"}}",
                escape_json(&batch.batch_id),
                escape_json(&pushed.commit_oid),
                pushed.witness_label,
                err.code(),
                err.exit_code(),
                escape_json(&err.fix()),
            );
            (
                i32::from(err.exit_code()),
                format!("{json}\n"),
                format!("{err}\n"),
            )
        }
        "stale-anchor" => {
            let (mut store, reader, anchor, batch) =
                match build_real_ledger_for_batch(WorldKind::Shadow, "e2e-stale-anchor") {
                    Ok(v) => v,
                    Err(e) => return (5, String::new(), format!("{e}\n")),
                };
            let bare_dir = sandbox_dir.join("bare-stale-anchor.git");
            let work_dir = sandbox_dir.join("work-stale-anchor");
            if let Err(e) = init_local_bare_repo(&bare_dir) {
                return (5, String::new(), format!("{e}\n"));
            }
            let pushed = match push_anchor_to_local_bare_standin(
                &bare_dir,
                &work_dir,
                &batch,
                &anchor,
                4_000_000,
                4_500_000,
                &key,
                SIM_STANDIN_REMOTE_URI,
            ) {
                Ok(v) => v,
                Err(e) => return (8, String::new(), format!("{e}\n")),
            };
            // Advance live BD-031 CELL-TAPE to seq 1 so the anchored head is now stale!
            let mut tape_w = LedgerWriter::open(
                &mut store,
                WorldKind::Shadow,
                CellId::Tape,
                1,
                &mut ledger_sink,
            )
            .expect("re-open CELL-TAPE");
            tape_w
                .append(
                    &mut store,
                    AppendRequest {
                        world: WorldKind::Shadow,
                        kind: RecordKind::TapeEntry,
                        body_bytes: b"tape:wonder:2026-02:later-vintage".to_vec(),
                        deps: Vec::new(),
                        recorded: RecordTime::new(4_600_000, "sim_virtual_clock", 0).expect("rt"),
                        metadata: MetadataContract::non_personal(),
                        expected_seq: Some(1),
                    },
                    &mut ledger_sink,
                )
                .expect("append CELL-TAPE seq 1");
            tape_w.close(&mut store).expect("close CELL-TAPE");

            let err = verify_witness_receipt_against_ledger(
                &reader,
                &mut store,
                &pushed.receipt,
                pushed.body_digest,
                AnchorFreshness::RequireCurrentHead,
                &[],
                &key,
                true,
                &mut ledger_sink,
                &mut witness_sink,
            )
            .expect_err("stale anchor must refuse 233");

            // Also confirm HighWaterWitness above anchor refuses 233.
            let hww = high_water_witness_for_receipt(
                CellId::Tape,
                WitnessedState::SpentAuthority,
                5,
                Digest32::blake3(b"hww-seq-5"),
                pushed.receipt_id,
            );
            let hww_err = verify_witness_receipt_against_ledger(
                &reader,
                &mut store,
                &pushed.receipt,
                pushed.body_digest,
                AnchorFreshness::HistoricalPrefixAllowed,
                &[hww],
                &key,
                true,
                &mut ledger_sink,
                &mut witness_sink,
            )
            .expect_err("HWW stale anchor must refuse 233");
            assert_eq!(hww_err.code(), 233);

            let json = format!(
                "{{\"ok\":false,\"fixture\":\"stale-anchor\",\"batch_id\":\"{}\",\"commit_oid\":\"{}\",\"witness_mode\":\"{}\",\"eligible\":false,\"hww_refusal_code\":\"FDCARE-REF-233\",\"refusal_code\":\"FDCARE-REF-{}\",\"exit_code\":{},\"refusal_fix\":\"{}\"}}",
                escape_json(&batch.batch_id),
                escape_json(&pushed.commit_oid),
                pushed.witness_label,
                err.code(),
                err.exit_code(),
                escape_json(&err.fix()),
            );
            (
                i32::from(err.exit_code()),
                format!("{json}\n"),
                format!("{err}\n"),
            )
        }
        "wrong-head" => {
            let (mut store, reader, mut anchor, batch) =
                match build_real_ledger_for_batch(WorldKind::Shadow, "e2e-wrong-head") {
                    Ok(v) => v,
                    Err(e) => return (5, String::new(), format!("{e}\n")),
                };
            // Planted defect: replace CELL-FCST real committed head digest with a forged digest!
            for entry in &mut anchor.0 {
                if entry.0 == CellId::Forecast {
                    entry.2 = Digest32::blake3(b"planted-wrong-forecast-head");
                }
            }
            let bare_dir = sandbox_dir.join("bare-wrong-head.git");
            let work_dir = sandbox_dir.join("work-wrong-head");
            if let Err(e) = init_local_bare_repo(&bare_dir) {
                return (5, String::new(), format!("{e}\n"));
            }
            let pushed = match push_anchor_to_local_bare_standin(
                &bare_dir,
                &work_dir,
                &batch,
                &anchor,
                4_000_000,
                4_500_000,
                &key,
                SIM_STANDIN_REMOTE_URI,
            ) {
                Ok(v) => v,
                Err(e) => return (8, String::new(), format!("{e}\n")),
            };
            let err = verify_witness_receipt_against_ledger(
                &reader,
                &mut store,
                &pushed.receipt,
                pushed.body_digest,
                AnchorFreshness::HistoricalPrefixAllowed,
                &[],
                &key,
                true,
                &mut ledger_sink,
                &mut witness_sink,
            )
            .expect_err("wrong head must refuse 235");
            let json = format!(
                "{{\"ok\":false,\"fixture\":\"wrong-head\",\"batch_id\":\"{}\",\"commit_oid\":\"{}\",\"witness_mode\":\"{}\",\"eligible\":false,\"refusal_code\":\"FDCARE-REF-{}\",\"exit_code\":{},\"refusal_fix\":\"{}\"}}",
                escape_json(&batch.batch_id),
                escape_json(&pushed.commit_oid),
                pushed.witness_label,
                err.code(),
                err.exit_code(),
                escape_json(&err.fix()),
            );
            (
                i32::from(err.exit_code()),
                format!("{json}\n"),
                format!("{err}\n"),
            )
        }
        "doctor-clean" | "doctor-writable" => run_doctor_fixture(fixture, repo_root, sandbox_dir),
        "gate-audit" => run_gate_audit_fixture(sandbox_dir, &key),
        other => (
            2,
            String::new(),
            format!(
                "unknown `xtask anchor e2e-fixture` name '{other}'\n{}",
                anchor_usage()
            ),
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn run_descriptive_push_fixture(
    fixture: &str,
    batch_id: &str,
    sandbox_dir: &Path,
    key: &WitnessVerifierKey,
    prior_us: i64,
    received_us: i64,
    cutoff: CutoffSpec,
    observed_release_at: Option<DcInstant>,
) -> (i32, String, String) {
    let (_store, _reader, anchor, batch) =
        match build_real_ledger_for_batch(WorldKind::Shadow, batch_id) {
            Ok(v) => v,
            Err(e) => return (5, String::new(), format!("{e}\n")),
        };
    let bare_dir = sandbox_dir.join(format!("bare-{fixture}.git"));
    let work_dir = sandbox_dir.join(format!("work-{fixture}"));
    if let Err(e) = init_local_bare_repo(&bare_dir) {
        return (5, String::new(), format!("{e}\n"));
    }
    let pushed = match push_anchor_to_local_bare_standin(
        &bare_dir,
        &work_dir,
        &batch,
        &anchor,
        prior_us,
        received_us,
        key,
        SIM_STANDIN_REMOTE_URI,
    ) {
        Ok(v) => v,
        Err(e) => return (8, String::new(), format!("{e}\n")),
    };
    let mut sink = VecWitnessTraceSink::default();
    let assessed = match assess_batch_eligibility(
        &batch,
        cutoff,
        observed_release_at,
        Some(&pushed.receipt),
        Some(&anchor),
        key,
        true,
        &mut sink,
    ) {
        Ok(a) => a,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let json = render_assessment_json(
        fixture,
        &pushed.commit_oid,
        pushed.witness_label,
        &assessed,
        false,
    );
    let (exit_code, fix) = match &assessed.eligibility {
        BatchEligibility::Descriptive { exit_code, fix, .. } => {
            (i32::from(*exit_code), fix.clone())
        }
        _ => (8, "expected Descriptive(225) classification".to_owned()),
    };
    (
        exit_code,
        format!("{json}\n"),
        format!("FDCARE-REF-225 UnwitnessedForGate (exit {exit_code}): {fix}\n"),
    )
}

fn run_doctor_fixture(
    fixture: &str,
    repo_root: &Path,
    sandbox_dir: &Path,
) -> (i32, String, String) {
    let fdcare_bin = match std::env::var_os("FDCARE_BIN")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
    {
        Some(p) => p,
        None => match resolve_or_build_fdcare_bin(repo_root) {
            Ok(b) => b,
            Err(e) => return (5, String::new(), format!("failed to build fdcare: {e}\n")),
        },
    };
    let bare_dir = sandbox_dir.join(format!("doctor-{fixture}.git"));
    if let Err(e) = init_local_bare_repo(&bare_dir) {
        return (5, String::new(), format!("{e}\n"));
    }
    let writable = fixture == "doctor-writable";
    #[cfg(unix)]
    {
        let mode = if writable { 0o755 } else { 0o555 };
        for sub in [
            bare_dir.clone(),
            bare_dir.join("objects"),
            bare_dir.join("refs"),
        ] {
            if sub.exists() {
                let _ = fs::set_permissions(&sub, fs::Permissions::from_mode(mode));
            }
        }
    }

    let mut cmd = crate::refusals::fdcare_command(&fdcare_bin);
    cmd.args([
        "doctor",
        "--component",
        "anchor",
        "--remote",
        &bare_dir.to_string_lossy(),
        "--json",
    ])
    .current_dir(repo_root)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    // Scrub ambient credential env vars so this fixture tests strictly the remote permission check.
    for var in [
        "FDCARE_ANCHOR_PUSH_KEY",
        "FDCARE_ANCHOR_CREDENTIAL",
        "FDCARE_ANCHOR_TOKEN",
        "FDCARE_ANCHOR_REMOTE",
        "GIT_ASKPASS",
        "SSH_ASKPASS",
        "GIT_SSH_COMMAND",
        "GIT_SSH",
        "SSH_AUTH_SOCK",
        "GH_TOKEN",
        "GITHUB_TOKEN",
    ] {
        cmd.env_remove(var);
    }

    let out = match cmd.output() {
        Ok(o) => o,
        Err(e) => {
            return (
                5,
                String::new(),
                format!("failed to execute fdcare doctor: {e}\n"),
            );
        }
    };

    // Restore write bits under sandbox so subsequent tools never choke on read-only dirs.
    #[cfg(unix)]
    {
        for sub in [
            bare_dir.clone(),
            bare_dir.join("objects"),
            bare_dir.join("refs"),
        ] {
            if sub.exists() {
                let _ = fs::set_permissions(&sub, fs::Permissions::from_mode(0o755));
            }
        }
    }

    let exit_code = out.status.code().unwrap_or(5);
    let stderr_str = String::from_utf8_lossy(&out.stderr).into_owned();
    if writable {
        let fix = "re-anchor; the batch stays gate-ineligible (remove agent write access to anchor remote)";
        if exit_code != 8 || !stderr_str.contains("FDCARE-REF-239") {
            return (
                5,
                String::new(),
                format!(
                    "expected fdcare doctor --component anchor to refuse FDCARE-REF-239 (exit 8), got exit={exit_code} stderr={stderr_str}\n"
                ),
            );
        }
        let json = format!(
            "{{\"ok\":false,\"fixture\":\"doctor-writable\",\"component\":\"anchor\",\"agent_writable_detected\":true,\"fdcare_exit\":{exit_code},\"refusal_code\":\"FDCARE-REF-239\",\"exit_code\":8,\"refusal_fix\":\"{}\"}}\n",
            escape_json(fix)
        );
        // Emit deterministic sandbox-path-free stderr so `xtask e2e --replay anchor` stays byte-identical.
        let det_stderr = format!("FDCARE-REF-239 WitnessInvalid (exit 8): {fix}\n");
        (exit_code, json, det_stderr)
    } else {
        let json = format!(
            "{{\"ok\":true,\"fixture\":\"doctor-clean\",\"component\":\"anchor\",\"agent_has_write_credential\":false,\"remote_writable\":false,\"fdcare_exit\":{exit_code}}}\n"
        );
        (exit_code, json, String::new())
    }
}

fn run_gate_audit_fixture(sandbox_dir: &Path, key: &WitnessVerifierKey) -> (i32, String, String) {
    let cutoff = CutoffSpec::Availability {
        lower_bound: Some(DcInstant::from_micros(5_000_000)),
    };
    let mut assessments: Vec<BatchWitnessAssessment> = Vec::new();
    let mut sink = NullWitnessTraceSink;

    let cases: [(&str, i64, i64, Option<i64>, bool); 5] = [
        ("audit-eligible", 4_000_000, 4_500_000, None, false),
        (
            "audit-early-release",
            4_000_000,
            4_500_000,
            Some(4_200_000),
            false,
        ),
        ("audit-delayed-pull", 5_100_000, 5_500_000, None, false),
        ("audit-tampered-token", 4_000_000, 4_500_000, None, true),
        ("audit-overlapping", 4_500_000, 5_500_000, None, false),
    ];

    for (name, prior_us, recv_us, rel_us, tamper) in cases {
        let (_store, _reader, anchor, batch) =
            match build_real_ledger_for_batch(WorldKind::Shadow, name) {
                Ok(v) => v,
                Err(e) => return (5, String::new(), format!("{e}\n")),
            };
        let bare = sandbox_dir.join(format!("gate-{name}.git"));
        let work = sandbox_dir.join(format!("gate-work-{name}"));
        if let Err(e) = init_local_bare_repo(&bare) {
            return (5, String::new(), format!("{e}\n"));
        }
        let mut pushed = match push_anchor_to_local_bare_standin(
            &bare,
            &work,
            &batch,
            &anchor,
            prior_us,
            recv_us,
            key,
            SIM_STANDIN_REMOTE_URI,
        ) {
            Ok(v) => v,
            Err(e) => return (8, String::new(), format!("{e}\n")),
        };
        if tamper {
            pushed.receipt.token[18] ^= 0x40;
        }
        let assessed = match assess_batch_eligibility(
            &batch,
            cutoff,
            rel_us.map(DcInstant::from_micros),
            Some(&pushed.receipt),
            Some(&anchor),
            key,
            true,
            &mut sink,
        ) {
            Ok(a) => a,
            Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
        };
        assessments.push(assessed);
    }

    // Add Sim batch (requires no witness, labeled SimOnly).
    let (_store_s, _reader_s, anchor_s, sim_batch) =
        match build_real_ledger_for_batch(WorldKind::Sim, "audit-sim-only") {
            Ok(v) => v,
            Err(e) => return (5, String::new(), format!("{e}\n")),
        };
    let sim_assessed = assess_batch_eligibility(
        &sim_batch,
        cutoff,
        None,
        None,
        Some(&anchor_s),
        key,
        true,
        &mut sink,
    )
    .expect("sim assess");
    assessments.push(sim_assessed);

    let outcome = evaluate_gate_anchor_01(&assessments);

    // Planted gate-failure positive control: 1 late batch forced Eligible MUST fail the gate!
    let mut forged = assessments[0].clone();
    forged.eligibility = BatchEligibility::Eligible {
        receipt_id: forged.receipt_id.expect("id"),
        accepted: Interval::new(
            DcInstant::from_micros(4_500_000),
            DcInstant::from_micros(5_000_000),
        )
        .expect("interval"),
        effective_cutoff_lower: DcInstant::from_micros(5_000_000),
        is_sim_witness: true,
    };
    let planted_late_failed = !evaluate_gate_anchor_01(&[forged]).passed;

    let ok = outcome.passed && planted_late_failed;
    let json = format!(
        "{{\"ok\":{ok},\"gate\":\"GATE-ANCHOR-01\",\"outcome\":\"{}\",\"witness_mode\":\"SimWitness\",\"non_sim_batches\":{},\"eligible_batches\":{},\"descriptive_225_batches\":{},\"invalid_239_batches\":{},\"sim_only_batches\":{},\"violations\":{},\"planted_one_late_fails_gate\":{planted_late_failed}}}\n",
        if ok { "Passed" } else { "FailedMachinery" },
        outcome.non_sim_batches,
        outcome.eligible_batches,
        outcome.descriptive_225_batches,
        outcome.invalid_239_batches,
        outcome.sim_only_batches,
        outcome.violations.len(),
    );
    (if ok { 0 } else { 8 }, json, String::new())
}

fn render_assessment_json(
    fixture: &str,
    commit_oid: &str,
    witness_mode: &str,
    a: &BatchWitnessAssessment,
    ok: bool,
) -> String {
    let (acc_lo, acc_hi) = match a.accepted {
        Some(iv) => (
            iv.lo().as_micros().to_string(),
            iv.hi().as_micros().to_string(),
        ),
        None => ("null".to_owned(), "null".to_owned()),
    };
    let cutoff_str = match a.effective_cutoff_lower {
        Some(c) => c.as_micros().to_string(),
        None => "null".to_owned(),
    };
    let receipt_str = match a.receipt_id {
        Some(id) => format!("\"{}\"", id.to_hex()),
        None => "null".to_owned(),
    };
    let anchor_str = match a.anchor_ref {
        Some(ar) => format!("\"{}\"", ar.as_digest().to_hex()),
        None => "null".to_owned(),
    };
    let (elig_state, reason_json, ref_code_json, ref_fix_json) = match &a.eligibility {
        BatchEligibility::Eligible { .. } => (
            "Eligible",
            "null".to_owned(),
            "null".to_owned(),
            "null".to_owned(),
        ),
        BatchEligibility::Descriptive {
            reason,
            refusal_code,
            fix,
            ..
        } => (
            "Descriptive",
            format!("\"{}\"", reason.as_str()),
            format!("\"FDCARE-REF-{refusal_code}\""),
            format!("\"{}\"", escape_json(fix)),
        ),
        BatchEligibility::SimOnly { label } => (
            *label,
            "null".to_owned(),
            "null".to_owned(),
            "null".to_owned(),
        ),
    };
    format!(
        "{{\"ok\":{ok},\"fixture\":\"{}\",\"batch_id\":\"{}\",\"body_digest\":\"{}\",\"anchor_ref\":{anchor_str},\"commit_oid\":\"{}\",\"witness_mode\":\"{}\",\"accepted_lo_us\":{acc_lo},\"accepted_hi_us\":{acc_hi},\"cutoff_lower_us\":{cutoff_str},\"eligible\":{},\"eligibility_state\":\"{elig_state}\",\"descriptive_reason\":{reason_json},\"receipt_id\":{receipt_str},\"refusal_code\":{ref_code_json},\"refusal_fix\":{ref_fix_json}}}",
        escape_json(fixture),
        escape_json(&a.batch_id),
        a.body_digest.to_hex(),
        escape_json(commit_oid),
        escape_json(witness_mode),
        a.eligibility.is_eligible(),
    )
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_remotes_are_strictly_refused() {
        for bad in [
            "https://github.com/org/anchors.git",
            "http://anchors.example/repo.git",
            "ssh://git@anchors.example/repo.git",
            "git://anchors.example/repo.git",
            "git@github.com:org/anchors.git",
            "",
        ] {
            assert!(
                reject_network_remote_url(bad).is_err(),
                "expected network remote '{bad}' to be refused"
            );
        }
        assert!(reject_network_remote_url("/tmp/local-bare.git").is_ok());
        assert!(reject_network_remote_url("./target/bare.git").is_ok());
    }

    #[test]
    fn local_bare_repo_push_binds_real_bd031_anchor_and_is_deterministic() {
        let scratch = AnchorScratchGuard(
            std::env::temp_dir().join(format!("fdcare-xtask-anchor-unit-{}", std::process::id())),
        );
        let root = &scratch.0;
        let key = sim_shim_verifier_key();
        let (mut store, reader, anchor, batch) =
            build_real_ledger_for_batch(WorldKind::Shadow, "unit-det-push")
                .expect("build real BD-031 ledger");

        let bare_a = root.join("bare-a.git");
        let work_a = root.join("work-a");
        init_local_bare_repo(&bare_a).expect("init bare a");
        let push_a = push_anchor_to_local_bare_standin(
            &bare_a,
            &work_a,
            &batch,
            &anchor,
            4_000_000,
            4_500_000,
            &key,
            SIM_STANDIN_REMOTE_URI,
        )
        .expect("push a");

        let bare_b = root.join("bare-b.git");
        let work_b = root.join("work-b");
        init_local_bare_repo(&bare_b).expect("init bare b");
        let push_b = push_anchor_to_local_bare_standin(
            &bare_b,
            &work_b,
            &batch,
            &anchor,
            4_000_000,
            4_500_000,
            &key,
            SIM_STANDIN_REMOTE_URI,
        )
        .expect("push b");

        // Deterministic git commit OID and canonical FMT-WITNESS-1 receipt across independent repos!
        assert_eq!(push_a.commit_oid, push_b.commit_oid);
        assert_eq!(push_a.receipt_id, push_b.receipt_id);
        assert_eq!(push_a.witness_label, "SimWitness");

        // Verify pushed receipt directly against live BD-031 ledger store.
        let mut ledger_sink = NoopTraceSink;
        let mut witness_sink = NullWitnessTraceSink;
        let verified = verify_witness_receipt_against_ledger(
            &reader,
            &mut store,
            &push_a.receipt,
            push_a.body_digest,
            AnchorFreshness::RequireCurrentHead,
            &[],
            &key,
            true,
            &mut ledger_sink,
            &mut witness_sink,
        )
        .expect("verified against live BD-031 store");
        assert!(verified.is_sim_witness);
        assert_eq!(verified.commit_oid, push_a.commit_oid);
    }
}
