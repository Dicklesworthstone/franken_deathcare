//! Native publisher-shaped inputs through the real ingest executable. These are
//! synthetic parser tests, never live captures or witnessed tape evidence.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256};

const TERMS: &[u8] = b"synthetic public-use terms v1";
const COUNTIES: &[u8] = b"01001\n01003\n01005\n";
const HEADER: &str = "\"Notes\"\t\"County\"\t\"County Code\"\t\"Month\"\t\"Month Code\"\t\"Deaths\"\t\"Population\"\t\"Crude Rate\"\n";

fn fixture(name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let base = std::env::var_os("BUILD_SSD")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target"));
    let dir = base
        .join("test-scratch")
        .join(format!("wonder-{name}-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("terms.txt"), TERMS).unwrap();
    fs::write(dir.join("counties.txt"), COUNTIES).unwrap();
    fs::write(dir.join("config.toml"), format!(
        "basis = \"residence\"\nedition = \"synthetic-provisional-v1\"\ndata_vintage = \"2026-11-30\"\npop_vintage = \"synthetic-pop-2025\"\nterms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
        Sha256::digest(TERMS), Sha256::digest(COUNTIES),
    )).unwrap();
    dir
}

fn row(county: &str, deaths: &str, population: &str, rate: &str) -> String {
    format!(
        "\"\"\t\"Synthetic County\"\t\"{county}\"\t\"January\"\t\"2026/01\"\t{deaths}\t{population}\t{rate}\n"
    )
}

fn run(dir: &Path, label: &str) -> Output {
    let result = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"))
        .args(["wonder-read", "--config"])
        .arg(dir.join("config.toml"))
        .arg("--data")
        .arg(dir.join("export.tsv"))
        .arg("--counties")
        .arg(dir.join("counties.txt"))
        .arg("--terms")
        .arg(dir.join("terms.txt"))
        .output()
        .unwrap();
    let logs = dir.parent().unwrap().parent().unwrap().join("test-logs");
    fs::create_dir_all(&logs).unwrap();
    fs::write(logs.join(format!("{}-{label}.jsonl", dir.file_name().unwrap().to_str().unwrap())), format!(
        "{{\"command\":\"fdcare-ingest wonder-read\",\"fixture\":\"synthetic\",\"exit_code\":{},\"stdout_blake3\":\"{}\",\"stderr_blake3\":\"{}\"}}\n",
        result.status.code().unwrap_or(-1), Digest32::blake3(&result.stdout), Digest32::blake3(&result.stderr),
    )).unwrap();
    result
}

fn input_digest(dir: &Path) -> Vec<(String, Digest32)> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().into_string().unwrap(),
                Digest32::blake3(&fs::read(entry.path()).unwrap()),
            )
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

#[test]
fn native_export_is_normalized_deterministically_without_changing_inputs() {
    let dir = fixture("native");
    let text = format!("\u{feff}{HEADER}{}{}{}\"---\"\t\t\t\t\t\t\t\n\"Query Parameters\"\t\t\t\t\t\t\t\n\"Group By: County; Month\"\t\t\t\t\t\t\t\n\"Data Vintage: 2026-11-30\"\t\t\t\t\t\t\t\n",
        row("01005", "Missing", "Not Applicable", "Not Applicable"),
        row("01001", "0", "100,000", "0.0"),
        row("01003", "Suppressed", "Suppressed", "Suppressed"),
    ).replace('\n', "\r\n");
    fs::write(dir.join("export.tsv"), text).unwrap();
    let before = input_digest(&dir);
    let first = run(&dir, "first");
    assert!(
        first.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&first.stdout),
        String::from_utf8_lossy(&first.stderr)
    );
    let output = String::from_utf8(first.stdout.clone()).unwrap();
    let lines: Vec<_> = output.lines().collect();
    assert_eq!(lines.len(), 4);
    assert!(lines[0].contains("\"lane\":\"wonder-provisional-residence\""));
    assert!(lines[0].contains("\"witnessed\":false"));
    assert!(lines[0].contains("\"metadata_basis\":\"operator-declared\""));
    assert!(lines[1].contains("\"county_fips\":\"01001\""));
    assert!(lines[1].contains("\"deaths\":{\"kind\":\"observed\",\"value\":\"0\"}"));
    assert!(lines[2].contains("\"deaths\":{\"kind\":\"suppressed\",\"lo\":\"0\",\"hi\":\"9\"}"));
    assert!(lines[2].contains("\"population\":{\"kind\":\"withheld\"}"));
    assert!(lines[3].contains("\"deaths\":{\"kind\":\"missing\"}"));
    let second = run(&dir, "repeat");
    assert!(second.status.success());
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(before, input_digest(&dir));
}

#[test]
fn invalid_later_rows_and_source_pin_failures_never_emit_partial_observations() {
    let dir = fixture("refusal");
    let good = format!("{HEADER}{}", row("01001", "0", "100000", "0"));
    fs::write(
        dir.join("export.tsv"),
        format!("{good}{}", row("01003", "8", "100000", "Unreliable")),
    )
    .unwrap();
    let invalid = run(&dir, "protected");
    let stdout = String::from_utf8(invalid.stdout).unwrap();
    assert!(!invalid.status.success());
    assert_eq!(stdout.lines().count(), 1);
    assert!(stdout.contains("FDCARE-REF-255"));
    assert!(!stdout.contains("Synthetic County"));
    assert!(!stdout.contains("\"county_fips\""));
    fs::write(dir.join("export.tsv"), &good).unwrap();
    fs::write(dir.join("terms.txt"), b"changed terms").unwrap();
    let terms = run(&dir, "terms-drift");
    assert_eq!(terms.status.code(), Some(7));
    assert!(String::from_utf8_lossy(&terms.stdout).contains("FDCARE-REF-260"));
    fs::write(dir.join("terms.txt"), TERMS).unwrap();
    let config = fs::read_to_string(dir.join("config.toml")).unwrap();
    fs::write(
        dir.join("config.toml"),
        config.replace("data_vintage = \"2026-11-30\"\n", ""),
    )
    .unwrap();
    let vintage = run(&dir, "missing-vintage");
    assert_eq!(vintage.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&vintage.stdout).contains("FDCARE-REF-252"));
}
