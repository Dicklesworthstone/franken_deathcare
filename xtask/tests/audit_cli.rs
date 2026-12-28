//! Exercise argument selection and exclusive log creation through the real CLI.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const CASES: [(&str, &str, &str, &str); 2] = [
    (
        "check-day1-manifest",
        "--manifest",
        "unsigned-strict",
        "day1-manifest.jsonl",
    ),
    (
        "check-pool-read",
        "--file",
        "unsigned-template-strict",
        "pool-read.jsonl",
    ),
];

fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

fn scratch(label: &str) -> PathBuf {
    let logs = repo().join("target/test-logs");
    fs::create_dir_all(&logs).unwrap();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = logs.join(format!("audit-{label}-{}-{stamp}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    dir
}

fn audit(command: &str, root: &Path) -> Command {
    let mut child = Command::new(env!("CARGO_BIN_EXE_xtask"));
    child
        .env_remove("CARGO_MANIFEST_DIR")
        .current_dir(root)
        .arg(command);
    child
}

fn wrong_mode(command: &str, root: &Path, args: &[&str]) {
    let out = audit(command, root)
        .env("TMPDIR", root)
        .args(args)
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{command} {args:?}: {out:?}");
    assert!(
        out.stdout.is_empty() && error.contains("FDCARE-REF-346"),
        "{out:?}"
    );
    assert!(
        fs::read_dir(root).unwrap().next().is_none(),
        "{command} {args:?}"
    );
}

#[test]
fn audit_cli_controls_never_replace_checks_in_either_order() {
    let root = scratch("selection");
    for (command, input, case, _) in CASES {
        let control = ["--negative", case];
        let mut checks: Vec<&[&str]> = vec![
            &["--run-negatives"],
            &["--prep-check"],
            &["--log", "new/log"],
            &["--cas", "objects"],
            &control,
        ];
        let record = [input, "absent"];
        checks.push(&record);
        if input == "--manifest" {
            checks.push(&["--witness", "unsigned"]);
        }
        for check in checks {
            wrong_mode(command, &root, &[&control[..], check].concat());
            wrong_mode(command, &root, &[check, &control[..]].concat());
        }
        for flag in [input, "--log", "--cas", "--negative", "--witness"] {
            wrong_mode(command, &root, &[flag, "--json"]);
            wrong_mode(command, &root, &[flag, "  "]);
            wrong_mode(command, &root, &[flag]);
            wrong_mode(command, &root, &[flag, "first", flag, "second"]);
        }
        for flag in ["--prep-check", "--run-negatives", "--json"] {
            wrong_mode(command, &root, &[flag, flag]);
        }
        wrong_mode(command, &root, &[input, "missing", "--log", "./missing"]);
        wrong_mode(
            command,
            &root,
            &["--cas", "objects", "--log", "objects/result"],
        );
        wrong_mode(command, &root, &["--witness", "w", "--log", "w"]);
        wrong_mode(command, &root, &["--negative", "unknown"]);
        let single = audit(command, repo())
            .args(["--json", "--negative", case])
            .output()
            .unwrap();
        assert!(single.status.success(), "{single:?}");
        let text = String::from_utf8(single.stdout).unwrap();
        assert!(text.contains(&format!("\"case\":\"{case}\"")), "{text}");
        assert!(
            text.contains("\"observed_refusal\":\"FDCARE-REF-526\""),
            "{text}"
        );
        assert!(
            text.contains("\"ok\":true") && !text.contains("\"audit\":"),
            "{text}"
        );
    }
}

fn log_path(out: &Output) -> PathBuf {
    let report = xtask::e2e::parse_json(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
    PathBuf::from(report.as_object().unwrap()["log_path"].as_str().unwrap())
}

#[test]
fn audit_cli_repeat_missing_input_preserves_each_result_and_the_input_path() {
    let root = scratch("repeat");
    for (command, input, _, name) in CASES {
        let check = |path: &Path| {
            let out = audit(command, &root)
                .args(["--json", input])
                .arg(path)
                .output()
                .unwrap();
            assert_eq!(out.status.code(), Some(3), "{out:?}");
            log_path(&out)
        };
        let default = root.join("target/test-logs").join(name);
        let skipped = check(&default);
        assert!(!default.exists());
        assert!(skipped.is_file());
        let first = check(Path::new("missing-one"));
        assert_eq!(first, default);
        let original = fs::read(&first).unwrap();
        assert!(!original.is_empty());
        let second = check(Path::new("missing-two"));
        assert_ne!(first, second);
        assert_eq!(second.parent(), first.parent());
        assert!(second.is_file());
        assert_eq!(fs::read(first).unwrap(), original);
    }
}

#[test]
fn audit_cli_only_one_writer_gets_a_named_log() {
    let dir = scratch("race");
    for (command, _, _, name) in CASES {
        let path = dir.join(name);
        let writer = || {
            audit(command, repo())
                .args(["--json", "--prep-check", "--log"])
                .arg(&path)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        };
        let mut results = [writer(), writer()].map(|child| child.wait_with_output().unwrap());
        results.sort_by_key(|o| o.status.code());
        let [winner, other] = results;
        assert!(winner.status.success(), "{winner:?}");
        assert_eq!(log_path(&winner), path);
        assert_eq!(other.status.code(), Some(8), "{other:?}");
        assert!(String::from_utf8_lossy(&other.stderr).contains("FDCARE-REF-526"));
        let body = fs::read_to_string(&path).unwrap();
        assert_eq!(body.matches("\"record\":\"summary\"").count(), 1);
        assert!(body.contains("\"human_signoff_required\":true"));
        let alias = path.with_extension("alias");
        fs::hard_link(&path, &alias).unwrap();
        let retry = audit(command, &dir)
            .arg("--log")
            .arg(&alias)
            .output()
            .unwrap();
        assert_eq!(retry.status.code(), Some(8), "{retry:?}");
        assert!(String::from_utf8_lossy(&retry.stderr).contains("FDCARE-REF-526"));
        assert_eq!(fs::read_to_string(path).unwrap(), body);
    }
}
