//! `e2e:sealer-episode-lanes` (fdc-program-upi.1.179): the sealer's Real-lane refusal, driven through the
//! out-of-process `fdcare-sealer` binary only (no crate may depend on the sealer, `525`).
//!
//! The script records what one OS account can reach, and says so. The decedent generator's world flag uses the
//! same classifier as the episode boundary (`fdcare_sealer::protocol::is_real_world_id`) and must refuse every Real
//! form `325` while Sim selectors, including look-alikes, still generate. A real `fdcare-sealer serve` takes its
//! own uid as the sealer uid, so the `fdcare-sealer episode` probe from the same account is refused `618` at the
//! peer check, before its frame is read or any lane is classified, for a Real and a Sim selector alike. The
//! episode boundary past `G-SEAL` is driven across two processes by the sealer crate's own
//! `e2e_episode_lanes_across_isolated_processes`, using the documented unprivileged stand-in; real OS separation
//! (a dedicated sealer user) belongs to BD-053.
//!
//! Every step runs the sealer through `xtask sealer-lanes-fixture`, which reports with the sealer's reply who ran
//! it (`role`), the sealer command with temporary paths left out, the sealer binary's BLAKE3 and an
//! `inputs_digest` over that binary and the command's arguments, and keeps the sealer's own reply as the step's
//! evidence file. The harness adds the revision and the compiled xtask's BLAKE3 (`Step::with_provenance`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use fdcare_core::ids::Digest32;

use crate::e2e::{Expect, JsonValue, PathPat, RefusalCode, Script, Step, parse_json};

const USAGE: &str = "Usage: xtask sealer-lanes-fixture same-account | generate <STEP> <WORLD-ID>\n";

/// Who runs every process in this script: the agent's own OS account, never a separate sealer user.
const ROLE: &str = "agent-same-account";

/// The generator's public seed and batch size in every generator step.
const GENERATOR_ARGS: [&str; 4] = ["--seed", "7", "--count", "1"];

/// The same-account step, also the name of its evidence file.
const SAME_ACCOUNT_STEP: &str = "same-account-serve-refuses-618-first";

/// The task the same-account probes name.
const PROBE_TASK: &str = "KA-DC-08";

/// Real forms the CLI and the decedent generator refuse, with case and whitespace variants.
const REAL_FORMS: [&str; 4] = [
    "real:W-night",
    " REAL:W-night ",
    "prod-01",
    "us-production-01",
];

/// Probes the same-account phase sends, one connection each to the served socket.
const SAME_ACCOUNT_WORLDS: [&str; 2] = ["real:W-night", "sim:W-night"];

static RUN: AtomicU64 = AtomicU64::new(0);

fn expect_paths(base: Expect, checks: &[(&str, JsonValue)]) -> Expect {
    checks.iter().fold(base, |acc, (ptr, val)| {
        acc.with_json_path(ptr, val.clone())
            .expect("valid json pointer")
    })
}

/// The registered `e2e:sealer-episode-lanes` script.
#[must_use]
pub fn e2e_script() -> Script {
    let s = JsonValue::str;
    // Each step keeps the sealer's own reply as `<step>.json` and records who ran what on which build.
    let recorded = |name: &str, argv: Vec<String>, expect: Expect, checks: &[(&str, JsonValue)]| {
        let expect = expect_paths(expect, checks)
            .with_json_path("/role", s(ROLE))
            .expect("valid json pointer")
            .with_evidence(PathPat::Exact(format!("{name}.json")));
        Step::new(name, argv, expect).with_provenance()
    };
    let generate = |name: &str, world: &str, expect: Expect, checks: &[(&str, JsonValue)]| {
        let argv = ["xtask", "sealer-lanes-fixture", "generate", name, world]
            .map(str::to_owned)
            .to_vec();
        let mut checks = checks.to_vec();
        checks.extend([
            ("/command/0", s("fdcare-sealer")),
            ("/command/1", s("decedent-gen")),
            ("/command/3", JsonValue::str(world)),
        ]);
        recorded(name, argv, expect, &checks)
    };
    let mut steps: Vec<Step> = REAL_FORMS
        .into_iter()
        .enumerate()
        .map(|(n, world)| {
            generate(
                &format!("generator-real-form-{}", n + 1),
                world,
                Expect::ok()
                    .with_exit(7)
                    .with_refusal(RefusalCode::from_u16(325)),
                &[
                    ("/ok", JsonValue::Bool(false)),
                    ("/refusal_code", s("FDCARE-REF-325")),
                    ("/exit_code", JsonValue::Int(7)),
                    ("/refusal_fix", s("fdcare world list")),
                ],
            )
        })
        .collect();
    for (name, world) in [
        ("generator-sim", "sim:W-night"),
        ("generator-sim-look-alike", "sim:real-estate"),
    ] {
        steps.push(generate(
            name,
            world,
            Expect::ok(),
            &[
                ("/ok", JsonValue::Bool(true)),
                ("/sealer_boundary", s("out_of_process")),
                ("/world_id", s(world)),
                ("/seed", JsonValue::Int(7)),
            ],
        ));
    }
    let mut pointers = vec![
        ("/ok".to_owned(), JsonValue::Bool(true)),
        ("/isolation_mode".to_owned(), s("single_account_real_serve")),
        ("/serve_exit".to_owned(), JsonValue::Int(0)),
        ("/commands/0/1".to_owned(), s("serve")),
    ];
    for (n, world) in SAME_ACCOUNT_WORLDS.into_iter().enumerate() {
        pointers.extend([
            (format!("/probes/{n}/world"), s(world)),
            (format!("/probes/{n}/exit"), JsonValue::Int(7)),
            (format!("/probes/{n}/reply/stage"), s("health")),
            (
                format!("/probes/{n}/reply/refusal_code"),
                s("FDCARE-REF-618"),
            ),
            (
                format!("/probes/{n}/reply/refusal_fix"),
                s("fdcare doctor --component sealer"),
            ),
        ]);
    }
    let same_account: Vec<(&str, JsonValue)> = pointers
        .iter()
        .map(|(ptr, value)| (ptr.as_str(), value.clone()))
        .collect();
    steps.push(recorded(
        SAME_ACCOUNT_STEP,
        ["xtask", "sealer-lanes-fixture", "same-account"]
            .map(str::to_owned)
            .to_vec(),
        Expect::ok(),
        &same_account,
    ));
    Script {
        name: "sealer-episode-lanes".to_owned(),
        description: "fdc-program-upi.1.179: the sealer's Real-lane classifier refuses each Real form 325 through decedent-gen while Sim selectors and look-alikes generate; a real fdcare-sealer serve refuses a same-account episode probe 618 at the peer check before any lane is classified (single-account evidence; the stand-in boundary run is the sealer crate's e2e)".to_owned(),
        world_id: "sim-sealer-episode-lanes-001".to_owned(),
        seed: 179,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// CLI entrypoint for `xtask sealer-lanes-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    execute_in_sandbox(args, repo_root)
}

/// Sandbox entrypoint invoked by `xtask e2e` (`e2e:sealer-episode-lanes`).
#[must_use]
pub fn execute_in_sandbox(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let done = match args {
        [phase] if phase == "same-account" => {
            same_account(repo_root).map(|out| (0, out, String::new()))
        }
        [phase, step, world] if phase == "generate" => generate(repo_root, step, world),
        _ => return (2, String::new(), USAGE.to_owned()),
    };
    done.unwrap_or_else(|e| {
        (
            5,
            String::new(),
            format!("sealer-lanes fixture failed: {e}\n"),
        )
    })
}

/// Where a step keeps the sealer's reply: `<step>.json` in the sealed run's public directory, which the harness
/// names in `FDCARE_WORLD_DIR` for every step.
fn evidence_path(step: &str) -> Result<PathBuf, String> {
    if step.is_empty()
        || !step
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(format!("step name {step:?} is not lowercase letters, digits and hyphens"));
    }
    let dir = std::env::var_os("FDCARE_WORLD_DIR")
        .ok_or("FDCARE_WORLD_DIR is not set; run this step through `xtask e2e sealer-episode-lanes`")?;
    Ok(PathBuf::from(dir).join(format!("{step}.json")))
}

/// The sealer binary's BLAKE3, and a digest over that binary and the arguments a step gave it.
fn identity(sealer: &Path, args: &[&str]) -> Result<(String, String), String> {
    let bytes = fs::read(sealer).map_err(|e| format!("read {}: {e}", sealer.display()))?;
    let binary = Digest32::blake3(&bytes).to_hex();
    let mut input = binary.clone().into_bytes();
    for arg in args {
        input.push(0);
        input.extend_from_slice(arg.as_bytes());
    }
    Ok((binary, Digest32::blake3(&input).to_hex()))
}

/// The sealer's one-line JSON reply with the step's record fields added. A field the sealer already prints is an
/// error, never overwritten.
fn with_record(reply: &str, fields: Vec<(&str, JsonValue)>) -> Result<String, String> {
    let Ok(JsonValue::Object(mut map)) = parse_json(reply.trim()) else {
        return Err(format!("the sealer printed no JSON object: {reply:?}"));
    };
    for (key, value) in fields {
        if map.insert(key.to_owned(), value).is_some() {
            return Err(format!("the sealer's reply already has `{key}`"));
        }
    }
    Ok(JsonValue::Object(map).to_canonical_json() + "\n")
}

/// Run `fdcare-sealer decedent-gen` for one world. The sealer's exit code and stderr pass through unchanged, so a
/// refusal stays the sealer's own; its stdout is kept as the evidence file and printed with the record fields.
fn generate(repo_root: &Path, step: &str, world: &str) -> Result<(i32, String, String), String> {
    let evidence = evidence_path(step)?;
    let sealer = crate::wp14::resolve_or_build_fdcare_sealer_bin(repo_root)?;
    let mut args = vec!["decedent-gen", "--world-id", world];
    args.extend(GENERATOR_ARGS);
    let out = Command::new(&sealer)
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("run fdcare-sealer decedent-gen: {e}"))?;
    let reply = String::from_utf8(out.stdout).map_err(|e| e.to_string())?;
    fs::write(&evidence, &reply).map_err(|e| format!("write {}: {e}", evidence.display()))?;
    let (binary, inputs) = identity(&sealer, &args)?;
    let command = std::iter::once("fdcare-sealer")
        .chain(args.iter().copied())
        .map(JsonValue::str)
        .collect();
    let line = with_record(
        &reply,
        vec![
            ("role", JsonValue::str(ROLE)),
            ("command", JsonValue::Array(command)),
            ("sealer_blake3", JsonValue::str(binary)),
            ("inputs_digest", JsonValue::str(inputs)),
        ],
    )?;
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    Ok((out.status.code().unwrap_or(-1), line, stderr))
}

/// Socket paths must stay below `sun_path` (104 bytes on macOS, 108 on Linux): under the temp dir when it is
/// short, else under `/tmp`, as the sealer crate's own socket tests do. A build worker's per-project TMPDIR is long
/// enough that `serve` refused at bind (exit 7) before any probe ran.
fn socket_dir() -> PathBuf {
    let n = RUN.fetch_add(1, Ordering::Relaxed);
    let name = format!("fdsl-{}-{n}", std::process::id());
    let tmp = std::env::temp_dir();
    let root = if tmp.as_os_str().len() + name.len() + "/c.sock/".len() < 100 {
        tmp
    } else {
        PathBuf::from("/tmp")
    };
    root.join(name)
}

fn wait_within(child: &mut Child, limit: Duration, what: &str) -> Result<ExitStatus, String> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| format!("{what}: {e}"))? {
            return Ok(status);
        }
        if start.elapsed() > limit {
            // Our own child: stop it so a hung server cannot outlive the step.
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{what} did not finish within {limit:?}"));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// Start a real `fdcare-sealer serve` as this account, send each probe as its own `fdcare-sealer episode` process,
/// and report the replies. The output names no path, uid or pid, so two runs compare byte for byte: the commands
/// it records write `<temp>` for the socket and state paths.
fn same_account(repo_root: &Path) -> Result<String, String> {
    let evidence = evidence_path(SAME_ACCOUNT_STEP)?;
    let sealer = crate::wp14::resolve_or_build_fdcare_sealer_bin(repo_root)?;
    let max_requests = SAME_ACCOUNT_WORLDS.len().to_string();
    let serve_args = [
        "serve",
        "--state-dir",
        "<temp>",
        "--client-socket",
        "<temp>",
        "--admin-socket",
        "<temp>",
        "--max-requests",
        max_requests.as_str(),
    ];
    let probe_args = |world: &'static str| {
        ["episode", "--client-socket", "<temp>", "--task", PROBE_TASK, "--world", world]
    };
    let mut commands = vec![serve_args.to_vec()];
    commands.extend(SAME_ACCOUNT_WORLDS.map(|world| probe_args(world).to_vec()));
    let (binary, inputs) = identity(&sealer, &commands.concat())?;
    let report = same_account_replies(&sealer)?;
    fs::write(&evidence, &report).map_err(|e| format!("write {}: {e}", evidence.display()))?;
    let commands = commands
        .into_iter()
        .map(|args| {
            JsonValue::Array(
                std::iter::once("fdcare-sealer")
                    .chain(args)
                    .map(JsonValue::str)
                    .collect(),
            )
        })
        .collect();
    with_record(
        &report,
        vec![
            ("role", JsonValue::str(ROLE)),
            ("commands", JsonValue::Array(commands)),
            ("sealer_blake3", JsonValue::str(binary)),
            ("inputs_digest", JsonValue::str(inputs)),
        ],
    )
}

/// The served socket and its probes, as [`same_account`] reports them before the record fields are added.
fn same_account_replies(sealer: &Path) -> Result<String, String> {
    let dir = socket_dir();
    let socket = dir.join("c.sock");
    let mut serve = Command::new(sealer)
        .arg("serve")
        .arg("--state-dir")
        .arg(dir.join("state"))
        .arg("--client-socket")
        .arg(&socket)
        .arg("--admin-socket")
        .arg(dir.join("a.sock"))
        .arg("--max-requests")
        .arg(SAME_ACCOUNT_WORLDS.len().to_string())
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("start fdcare-sealer serve: {e}"))?;
    let start = Instant::now();
    while !socket.exists() {
        if let Some(status) = serve.try_wait().map_err(|e| e.to_string())? {
            return Err(format!(
                "fdcare-sealer serve exited with {status} before binding its socket"
            ));
        }
        if start.elapsed() > Duration::from_secs(60) {
            let _ = serve.kill();
            let _ = serve.wait();
            return Err("fdcare-sealer serve never bound its socket".to_owned());
        }
        thread::sleep(Duration::from_millis(20));
    }
    let mut probes = Vec::with_capacity(SAME_ACCOUNT_WORLDS.len());
    for world in SAME_ACCOUNT_WORLDS {
        let out = Command::new(sealer)
            .args(["episode", "--client-socket"])
            .arg(&socket)
            .args(["--task", PROBE_TASK, "--world", world])
            .env_clear()
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("run fdcare-sealer episode: {e}"))?;
        let reply = String::from_utf8(out.stdout).map_err(|e| e.to_string())?;
        let reply = reply.trim();
        if !reply.starts_with('{') || reply.contains("token") {
            let _ = serve.kill();
            let _ = serve.wait();
            return Err(format!("unexpected probe output for {world:?}: {reply:?}"));
        }
        probes.push(format!(
            "{{\"world\":\"{world}\",\"exit\":{},\"reply\":{reply}}}",
            out.status.code().unwrap_or(-1)
        ));
    }
    let status = wait_within(&mut serve, Duration::from_secs(60), "fdcare-sealer serve")?;
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"same-account\",\"isolation_mode\":\"single_account_real_serve\",\"probes\":[{}],\"serve_exit\":{}}}\n",
        probes.join(","),
        status.code().unwrap_or(-1)
    ))
}
