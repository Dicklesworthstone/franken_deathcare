//! BD-056: `fdcare doctor --component sealer` against a real `fdcare-sealer serve` process.
//!
//! The test runs the sealer and the client as the same OS user, so `G-SEAL` must refuse the
//! client with `618` before it reads the frame. The probe must report that refusal as
//! `unhealthy`/`separation_absent` (exit 4), never `healthy`. This exercises the `FMT-SEALER-1`
//! client codec in the `fdcare` binary end to end. The run logs to
//! `target/test-logs/orientation-sealer-probe.jsonl`.

#![forbid(unsafe_code)]

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use xtask::refusals::resolve_or_build_fdcare_bin;
use xtask::wp14::resolve_or_build_fdcare_sealer_bin;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf()
}

fn field<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\":\"");
    let start = json.find(&needle)? + needle.len();
    let end = json[start..].find('"')?;
    Some(&json[start..start + end])
}

#[cfg(unix)]
#[test]
fn doctor_reports_a_same_uid_sealer_as_separation_absent_never_healthy() {
    let root = repo_root();
    let sealer = resolve_or_build_fdcare_sealer_bin(&root).expect("fdcare-sealer binary");
    let fdcare = resolve_or_build_fdcare_bin(&root).expect("fdcare binary");
    // Unix socket paths must stay below `sun_path` (104 bytes on macOS, 108 on Linux): under the checkout's
    // target/test-tmp when that is short, else under /tmp, as the sealer lanes and the sealer crate's own socket tests
    // do. On a build worker the checkout's path made c.sock 111 bytes long, and serve never bound it.
    let name = format!("osp-{}", std::process::id());
    let local = root.join("target/test-tmp");
    let dir = if local.as_os_str().len() + name.len() + "/c.sock/".len() < 100 {
        local
    } else {
        PathBuf::from("/tmp")
    }
    .join(name);
    // Under /tmp a directory outlives its run; a socket left by an earlier run with this pid would pass for a bound one.
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let client = dir.join("c.sock");
    let admin = dir.join("a.sock");
    let log_path = root.join("target/test-logs/orientation-sealer-probe.jsonl");
    fs::create_dir_all(log_path.parent().unwrap()).unwrap();

    let mut server = Command::new(&sealer)
        .args(["serve", "--state-dir"])
        .arg(dir.join("state"))
        .arg("--client-socket")
        .arg(&client)
        .arg("--admin-socket")
        .arg(&admin)
        .args(["--max-requests", "1"])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn fdcare-sealer serve");
    let deadline = Instant::now() + Duration::from_secs(20);
    while !client.exists() {
        assert!(
            Instant::now() < deadline,
            "fdcare-sealer did not bind {} (log: {})",
            client.display(),
            log_path.display()
        );
        std::thread::sleep(Duration::from_millis(50));
    }

    let out = Command::new(&fdcare)
        .env_clear()
        .env("SOURCE_DATE_EPOCH", "1795996800")
        .env("FDCARE_SEALER_SOCKET", &client)
        .args(["doctor", "--component", "sealer", "--json"])
        .output()
        .expect("run fdcare doctor");
    let _ = server.wait_timeout_or_kill(Duration::from_secs(10));
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let state = field(&stdout, "state").unwrap_or("").to_owned();
    let envelope_status = field(&stdout, "status").unwrap_or("").to_owned();
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .unwrap();
    writeln!(
        log,
        "{{\"event\":\"sealer_probe\",\"component\":\"sealer\",\"exit\":{},\"envelope_status\":\"{envelope_status}\",\"state\":\"{state}\"}}",
        out.status.code().unwrap_or(-1)
    )
    .unwrap();

    assert_eq!(
        out.status.code(),
        Some(4),
        "{stdout} (log: {})",
        log_path.display()
    );
    assert_eq!(
        state,
        "separation_absent",
        "{stdout} (log: {})",
        log_path.display()
    );
    assert!(stdout.contains("\"FDCARE-REF-618\""), "{stdout}");
    assert!(!stdout.contains("\"status\":\"healthy\""), "{stdout}");
}

/// Wait for a child to exit, killing it after `limit`.
trait WaitOrKill {
    fn wait_timeout_or_kill(&mut self, limit: Duration) -> std::io::Result<()>;
}

impl WaitOrKill for std::process::Child {
    fn wait_timeout_or_kill(&mut self, limit: Duration) -> std::io::Result<()> {
        let deadline = Instant::now() + limit;
        while Instant::now() < deadline {
            if self.try_wait()?.is_some() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.kill()?;
        self.wait().map(|_| ())
    }
}
