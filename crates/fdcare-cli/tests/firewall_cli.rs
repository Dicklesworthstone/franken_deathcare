//! Real CLI execution of the four firewall arms. Test policies are isolated
//! copies; no protected registry or retained data is rewritten.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_cli::envelope::{Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::Digest32;
use fdcare_core::registry::{
    Milestone, TomlDocument, TomlValue, canonical_digest, canonicalize_toml,
    load_distribution_targets, load_lane_sink_matrix, parse_toml,
};
use fdcare_core::rights::firewall::{DistributionPolicy, evaluate_arm_a};
use fdcare_core::rights::label_classes::{evaluate_arm_b, evaluate_arm_c};
use fdcare_core::rights::lineage::evaluate_arm_d;
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const MATRIX: &str = include_str!("../../../registries/lane_sink_matrix.toml");
const TARGETS: &str = include_str!("../../../registries/distribution_targets.toml");
static NEXT: AtomicU64 = AtomicU64::new(0);

struct Fixture { root: PathBuf }

impl Fixture {
    fn new() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/firewall-cli")
            .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let catalog = WorldCatalog::new(vec![WorldDescriptor::new(
            WorldSelector::parse("sim:W-firewall-test").unwrap(), Digest32::blake3(b"firewall-test"),
        ).unwrap()]).unwrap();
        fs::write(root.join("catalog.toml"), catalog.to_toml()).unwrap();
        Self { root }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_fdcare"));
        cmd.env_clear().current_dir(&self.root).args(["data", "verify-firewall"])
            .args(args).arg("--json")
            .env("FDCARE_WORLD", "sim:W-firewall-test")
            .env("FDCARE_WORLD_CATALOG", self.root.join("catalog.toml"))
            .env("SOURCE_DATE_EPOCH", "1700000000");
        cmd
    }

    fn call(&self, args: &[&str], exit: i32) -> (Output, Envelope) {
        verify(self.command(args).output().unwrap(), exit)
    }

    fn policy(&self, matrix: &str, targets: &str) -> PathBuf {
        let root = self.root.join(format!("policy-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&root).unwrap();
        fs::write(root.join("lane_sink_matrix.toml"), matrix).unwrap();
        fs::write(root.join("distribution_targets.toml"), targets).unwrap();
        root
    }
}

fn verify(output: Output, exit: i32) -> (Output, Envelope) {
    let raw = std::str::from_utf8(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(exit), "{raw}\n{}", String::from_utf8_lossy(&output.stderr));
    assert!(raw.len() <= 32_768);
    let envelope = Envelope::decode_and_verify(raw.trim(), &VerifyOptions {
        require_certificate: true, ..VerifyOptions::default()
    }).unwrap_or_else(|error| panic!("{error}\n{raw}"));
    (output, envelope)
}

fn object(value: &JsonValue) -> &JsonObject { value.as_object().unwrap() }
fn text<'a>(obj: &'a JsonObject, key: &str) -> &'a str { obj.get(key).and_then(JsonValue::as_str).unwrap() }
fn flag(obj: &JsonObject, key: &str) -> bool { obj.get(key).and_then(JsonValue::as_bool).unwrap() }
fn firewall(envelope: &Envelope) -> &JsonObject { object(envelope.data().get("firewall").unwrap()) }
fn code(envelope: &Envelope) -> u16 { envelope.refusal().unwrap().code.as_u16() }

fn stamped(doc: &TomlDocument) -> String {
    canonicalize_toml(doc).replacen("[meta]\n",
        &format!("[meta]\ndigest = \"{}\"\n", canonical_digest(doc).to_hex()), 1)
}

#[test]
fn full_cli_run_agrees_with_independent_core_arms_and_is_deterministic() {
    let fixture = Fixture::new();
    let (first, full) = fixture.call(&["--matrix", "full"], 0);
    let (second, _) = fixture.call(&["--matrix", "full"], 0);
    assert_eq!(first.stdout, second.stdout);
    let data = firewall(&full);
    assert!(flag(data, "selected_checks_passed"));
    assert!(flag(data, "full_matrix_passed"));
    assert!(!flag(data, "ratified_gate_record"));
    assert!(!flag(data, "source_payloads_included"));
    assert_eq!(text(data, "checks"), "664");
    let summaries = data.get("arms").and_then(JsonValue::as_array).unwrap();
    let matrix = load_lane_sink_matrix(&parse_toml(MATRIX).unwrap(), Milestone::M0).unwrap();
    let targets = load_distribution_targets(&parse_toml(TARGETS).unwrap(), Milestone::M0).unwrap();
    let policy = DistributionPolicy::from_targets(&targets);
    let a = evaluate_arm_a(&matrix, &policy);
    let b = evaluate_arm_b(&matrix, &policy);
    let c = evaluate_arm_c();
    let d = evaluate_arm_d();
    for (index, (selection, count_field, count)) in [
        ("arm-a", "cells", a.summary.cells), ("arm-b", "cells", b.summary.cells),
        ("arm-c", "mutants", c.summary.mutants), ("arm-d", "fixtures", d.summary.fixtures),
    ].into_iter().enumerate() {
        let (_, arm) = fixture.call(&["--matrix", selection], 0);
        let arm = firewall(&arm);
        assert!(flag(arm, "selected_checks_passed"));
        assert!(!flag(arm, "full_matrix_passed"));
        let rows = arm.get("arms").and_then(JsonValue::as_array).unwrap();
        assert_eq!(rows, &summaries[index..index + 1]);
        assert_eq!(text(object(&rows[0]), count_field), count.to_string());
    }
    assert_eq!(text(object(&summaries[0]), "observed_allowed"), "18");
    assert_eq!(text(object(&summaries[2]), "controls_passed"), "12");
}

#[test]
fn diagnostic_contains_complete_checks_without_payloads_and_never_clobbers() {
    let fixture = Fixture::new();
    let (_, envelope) = fixture.call(&["--matrix", "full", "--out", "checks.jsonl"], 0);
    let path = fixture.root.join("checks.jsonl");
    let bytes = fs::read(&path).unwrap();
    assert!(flag(firewall(&envelope), "diagnostic_written"));
    assert_eq!(text(firewall(&envelope), "diagnostic_digest"), Digest32::blake3(&bytes).to_hex());
    let raw = std::str::from_utf8(&bytes).unwrap();
    assert_eq!(raw.lines().filter(|line| line.starts_with("{\"record\":\"check\"")).count(), 664);
    assert_eq!(raw.lines().filter(|line| line.starts_with("{\"record\":\"control\"")).count(), 12);
    for forbidden in ["synthetic_payload", "coarse_total", "terms bytes", "endpoint"] {
        assert!(!raw.contains(forbidden));
    }
    let (_, refused) = fixture.call(&["--matrix", "full", "--out", "checks.jsonl"], 2);
    assert_eq!(code(&refused), 346);
    assert_eq!(fs::read(path).unwrap(), bytes);
    let (_, refused) = fixture.call(&["--matrix", "full", "--out", "missing/checks.jsonl"], 8);
    assert_eq!(code(&refused), 526);
    assert!(!fixture.root.join("missing").exists());
    let (_, refused) = fixture.call(&["--matrix", "full", "--out", "../escape.jsonl"], 2);
    assert_eq!(code(&refused), 346);
}

#[test]
fn explicit_bad_policy_never_falls_back_and_inputs_remain_unchanged() {
    let fixture = Fixture::new();
    let root = fixture.policy(MATRIX, TARGETS);
    let before = fs::read(root.join("lane_sink_matrix.toml")).unwrap();
    verify(fixture.command(&["--matrix", "full"]).env("FDCARE_REGISTRIES_DIR", &root).output().unwrap(), 0);
    assert_eq!(fs::read(root.join("lane_sink_matrix.toml")).unwrap(), before);
    let corrupt = MATRIX.replacen("refusal = 260", "refusal = 259", 1);
    fs::write(root.join("lane_sink_matrix.toml"), &corrupt).unwrap();
    let (_, bad) = verify(fixture.command(&["--matrix", "full"])
        .env("FDCARE_REGISTRIES_DIR", &root).output().unwrap(), 8);
    assert_eq!(code(&bad), 235);
    assert_eq!(fs::read_to_string(root.join("lane_sink_matrix.toml")).unwrap(), corrupt);
    let (_, missing) = verify(fixture.command(&["--matrix", "arm-d"])
        .env("FDCARE_REGISTRIES_DIR", fixture.root.join("absent")).output().unwrap(), 8);
    assert_eq!(code(&missing), 526);
    let (_, empty) = verify(fixture.command(&["--matrix", "full"])
        .env("FDCARE_REGISTRIES_DIR", "").output().unwrap(), 2);
    assert_eq!(code(&empty), 346);
}

#[test]
fn planted_escape_and_false_denial_both_fail_with_complete_diagnostics() {
    let fixture = Fixture::new();
    let open = format!("{TARGETS}\n[[target]]\nid = \"test-only\"\nname = \"test only\"\nstatus = \"active\"\nmilestone = \"M0\"\n");
    let root = fixture.policy(MATRIX, &stamped(&parse_toml(&open).unwrap()));
    let (_, escaped) = verify(fixture.command(&["--matrix", "full", "--out", "escaped.jsonl"])
        .env("FDCARE_REGISTRIES_DIR", &root).output().unwrap(), 7);
    assert_eq!(code(&escaped), 259);
    assert!(!flag(firewall(&escaped), "selected_checks_passed"));
    assert_eq!(text(firewall(&escaped), "checks"), "664");
    assert!(flag(firewall(&escaped), "diagnostic_written"));

    let mut doc = parse_toml(MATRIX).unwrap();
    let Some(TomlValue::Array(controls)) = doc.root.get_mut("positive_control") else { panic!("controls"); };
    let control = controls.iter_mut().find_map(|value| {
        if let TomlValue::Table(table) = value
            && table.get("id").and_then(TomlValue::as_str) == Some("pc-L-SUP-mcp_payload-derived-read")
        { Some(table) } else { None }
    }).unwrap();
    let original = control.get("synthetic_payload").and_then(TomlValue::as_str).unwrap();
    let changed = original.replace("\"coarse_total\":24", "\"coarse_total\":4");
    assert_ne!(changed, original);
    control.insert("synthetic_payload".into(), TomlValue::Str(changed));
    let root = fixture.policy(&stamped(&doc), TARGETS);
    let (_, refused) = verify(fixture.command(&["--matrix", "full", "--out", "denied.jsonl"])
        .env("FDCARE_REGISTRIES_DIR", &root).output().unwrap(), 8);
    assert_eq!(code(&refused), 236);
    assert!(!flag(firewall(&refused), "full_matrix_passed"));
    let raw = fs::read_to_string(fixture.root.join("denied.jsonl")).unwrap();
    assert!(raw.contains("false_refusal"));
    assert!(!raw.contains("coarse_total"));
}

#[test]
fn exact_selector_usage_and_world_boundary_are_preserved() {
    let fixture = Fixture::new();
    for args in [vec![], vec!["--matrix", "all"], vec!["--matrix", "full", "extra"],
        vec!["--matrix", "full", "--matrix", "arm-a"]]
    {
        let (_, refused) = fixture.call(&args, 2);
        assert_eq!(code(&refused), 346);
    }
    let (_, real) = fixture.call(&["--matrix", "full", "--world", "real:closed", "--out", "real.jsonl"], 7);
    assert_eq!(code(&real), 325);
    assert!(!fixture.root.join("real.jsonl").exists());
}

#[cfg(unix)]
#[test]
fn symlink_output_and_symlink_policy_ancestors_are_refused() {
    let fixture = Fixture::new();
    let outside = fixture.root.join("unchanged.txt");
    fs::write(&outside, b"do not replace").unwrap();
    std::os::unix::fs::symlink(&outside, fixture.root.join("output.jsonl")).unwrap();
    let (_, refusal) = fixture.call(&["--matrix", "full", "--out", "output.jsonl"], 2);
    assert_eq!(code(&refusal), 346);
    assert_eq!(fs::read(&outside).unwrap(), b"do not replace");
    let policy = fixture.policy(MATRIX, TARGETS);
    let link = fixture.root.join("policy-link");
    std::os::unix::fs::symlink(policy, &link).unwrap();
    let (_, refusal) = verify(fixture.command(&["--matrix", "full"])
        .env("FDCARE_REGISTRIES_DIR", link).output().unwrap(), 8);
    assert_eq!(code(&refusal), 526);
}
