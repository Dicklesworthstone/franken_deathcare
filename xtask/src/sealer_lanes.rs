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

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step};

const USAGE: &str = "Usage: xtask sealer-lanes-fixture same-account\n";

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
    let generate = |world: &str| {
        vec![
            "fdcare-sealer".to_owned(),
            "decedent-gen".to_owned(),
            "--world-id".to_owned(),
            world.to_owned(),
            "--seed".to_owned(),
            "7".to_owned(),
            "--count".to_owned(),
            "1".to_owned(),
        ]
    };
    let mut steps: Vec<Step> = REAL_FORMS
        .into_iter()
        .enumerate()
        .map(|(n, world)| {
            Step::new(
                format!("generator-real-form-{}", n + 1),
                generate(world),
                expect_paths(
                    Expect::ok()
                        .with_exit(7)
                        .with_refusal(RefusalCode::from_u16(325)),
                    &[
                        ("/ok", JsonValue::Bool(false)),
                        ("/refusal_code", s("FDCARE-REF-325")),
                        ("/exit_code", JsonValue::Int(7)),
                        ("/refusal_fix", s("fdcare world list")),
                    ],
                ),
            )
        })
        .collect();
    for (name, world) in [
        ("generator-sim", "sim:W-night"),
        ("generator-sim-look-alike", "sim:real-estate"),
    ] {
        steps.push(Step::new(
            name,
            generate(world),
            expect_paths(
                Expect::ok(),
                &[
                    ("/ok", JsonValue::Bool(true)),
                    ("/sealer_boundary", s("out_of_process")),
                    ("/world_id", s(world)),
                ],
            ),
        ));
    }
    let mut pointers = vec![
        ("/ok".to_owned(), JsonValue::Bool(true)),
        ("/isolation_mode".to_owned(), s("single_account_real_serve")),
        ("/serve_exit".to_owned(), JsonValue::Int(0)),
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
    steps.push(Step::new(
        "same-account-serve-refuses-618-first",
        vec![
            "xtask".to_owned(),
            "sealer-lanes-fixture".to_owned(),
            "same-account".to_owned(),
        ],
        expect_paths(Expect::ok(), &same_account),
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
    match args {
        [phase] if phase == "same-account" => match same_account(repo_root) {
            Ok(out) => (0, out, String::new()),
            Err(e) => (
                5,
                String::new(),
                format!("sealer-lanes fixture failed: {e}\n"),
            ),
        },
        _ => (2, String::new(), USAGE.to_owned()),
    }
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
/// and report the replies. The output names no path, uid or pid, so two runs compare byte for byte.
fn same_account(repo_root: &Path) -> Result<String, String> {
    let sealer = crate::wp14::resolve_or_build_fdcare_sealer_bin(repo_root)?;
    let dir = socket_dir();
    let socket = dir.join("c.sock");
    let mut serve = Command::new(&sealer)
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
        let out = Command::new(&sealer)
            .args(["episode", "--client-socket"])
            .arg(&socket)
            .args(["--task", "KA-DC-08", "--world", world])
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
