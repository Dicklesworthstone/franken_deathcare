//! Native mortality capture, retained-input replay and signed revisions through
//! the real process. All inputs are synthetic; none is a witnessed tape batch.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion};
use fdcare_core::rights::{InputRole, LicenceLane, LineageNode, OdblClass};
use fdcare_core::time::CivilDate;
use fdcare_ingest::mortality_capture::read_wonder_capture;
use fdcare_ingest::snapshot::{SnapshotStore, SourceManifest};
use fdcare_ingest::wonder::{Revision, SourceCount};

const TERMS: &[u8] = b"Synthetic statistical-use terms; not a live source witness.";
const COUNTIES: &[u8] = b"01001\n01003\n01005\n01007\n";
const HEADER: &str = "Notes\tCounty\tCounty Code\tMonth\tMonth Code\tDeaths\tPopulation\tCrude Rate\n";
const QUERY: &str = "---\nQuery Parameters:\nGroup By: County; Month\nAll Causes\n";

fn clock_us() -> i64 {
    i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros()).unwrap()
}

fn fixture(label: &str) -> PathBuf {
    let base = std::env::var_os("BUILD_SSD")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-scratch"));
    let dir = base.join(format!(
        "mortality-{label}-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),
    ));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("terms.txt"), TERMS).unwrap();
    fs::write(dir.join("counties.txt"), COUNTIES).unwrap();
    let sources = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent().unwrap().parent().unwrap().join("registries/sources.toml");
    fs::copy(sources, dir.join("sources.toml")).unwrap();
    dir
}

fn metadata(days_ago: i64, terms: &[u8], counties: &[u8]) -> String {
    let today = clock_us().div_euclid(86_400_000_000);
    let vintage = CivilDate::from_unix_days(today - days_ago).unwrap();
    format!(
        "basis = \"residence\"\nedition = \"synthetic-provisional-v1\"\ndata_vintage = \"{vintage}\"\npop_vintage = \"synthetic-pop-2025\"\nterms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
        Sha256::digest(terms), Sha256::digest(counties),
    )
}

fn row(county: &str, deaths: &str, population: &str, rate: &str) -> String {
    format!("\tSynthetic County\t{county}\tJanuary\t2026/01\t{deaths}\t{population}\t{rate}\n")
}

fn inputs(dir: &Path, days_ago: i64, observed: &str) -> (Vec<u8>, Vec<u8>) {
    let metadata = metadata(days_ago, TERMS, COUNTIES).into_bytes();
    let data = format!(
        "{HEADER}{}{}{}{}{QUERY}",
        row("01001", observed, "100000", "Unreliable"),
        row("01003", "Suppressed", "Suppressed", "Suppressed"),
        row("01005", "Missing", "Not Applicable", "Not Applicable"),
        row("01007", "0", "100000", "0"),
    ).into_bytes();
    fs::write(dir.join("config.toml"), &metadata).unwrap();
    fs::write(dir.join("export.tsv"), &data).unwrap();
    (metadata, data)
}

fn capture_command(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
    command.arg("wonder-snapshot")
        .arg("--root").arg(dir.join("store"))
        .arg("--sources").arg(dir.join("sources.toml"))
        .arg("--config").arg(dir.join("config.toml"))
        .arg("--data").arg(dir.join("export.tsv"))
        .arg("--counties").arg(dir.join("counties.txt"))
        .arg("--terms").arg(dir.join("terms.txt"));
    command
}

fn record(dir: &Path, label: &str, command: &str, output: &Output) {
    let logs = dir.parent().unwrap().join("test-logs");
    fs::create_dir_all(&logs).unwrap();
    fs::write(logs.join(format!("{}-{label}.jsonl", dir.file_name().unwrap().to_str().unwrap())), format!(
        "{{\"command\":\"{command}\",\"fixture\":\"synthetic\",\"exit_code\":{},\"stdout_blake3\":\"{}\",\"stderr_blake3\":\"{}\"}}\n",
        output.status.code().unwrap_or(-1), Digest32::blake3(&output.stdout), Digest32::blake3(&output.stderr),
    )).unwrap();
}

fn capture(dir: &Path, label: &str) -> Output {
    let output = capture_command(dir).args(["--terms-confirmed", "--pii-stripped"]).output().unwrap();
    record(dir, label, "fdcare-ingest wonder-snapshot", &output);
    output
}

fn revisions(dir: &Path, from: Digest32, to: Digest32, label: &str) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"))
        .arg("wonder-revisions")
        .arg("--root").arg(dir.join("store"))
        .arg("--sources").arg(dir.join("sources.toml"))
        .arg("--from").arg(from.to_hex())
        .arg("--to").arg(to.to_hex())
        .output().unwrap();
    record(dir, label, "fdcare-ingest wonder-revisions", &output);
    output
}

fn assert_success(output: &Output) {
    assert!(output.status.success(), "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
}

fn assert_refusal(output: &Output, code: &str) {
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    assert!(stdout.contains(code), "{stdout}");
    assert!(!stdout.contains("\"county_fips\""), "{stdout}");
    assert!(!stdout.contains("Synthetic County"), "{stdout}");
    assert!(!stdout.contains("\"delta\""), "{stdout}");
}

fn manifests(dir: &Path) -> Vec<SourceManifest> {
    SnapshotStore::open(dir.join("store")).unwrap().load_history().unwrap()
}

#[test]
fn captures_reopen_original_inputs_and_report_signed_twelve_to_eleven_revision() {
    let dir = fixture("roundtrip");
    let (first_metadata, first_data) = inputs(&dir, 2, "12");
    let before = clock_us();
    let first = capture(&dir, "first");
    let after = clock_us();
    assert_success(&first);
    let stdout = String::from_utf8_lossy(&first.stdout);
    assert_eq!(stdout.lines().count(), 1);
    assert!(stdout.contains("\"capture_status\":\"OperatorProvided\""));
    assert!(stdout.contains("\"witnessed\":false"));
    assert!(!stdout.contains("\"county_fips\""));
    let (second_metadata, second_data) = inputs(&dir, 1, "11");
    assert_success(&capture(&dir, "second"));
    let records = manifests(&dir);
    assert_eq!(records.len(), 2);
    assert!((before..=after).contains(&records[0].fetched.as_micros()));
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    for (manifest, config, data) in [
        (&records[0], first_metadata.as_slice(), first_data.as_slice()),
        (&records[1], second_metadata.as_slice(), second_data.as_slice()),
    ] {
        assert_eq!(manifest.wire_version, ManifestVersion::V2);
        assert!(manifest.resolver.is_none());
        assert_eq!(manifest.lane, LicenceLane::WonderSuppressed);
        assert_eq!(manifest.source_id, "1.02");
        assert_eq!(manifest.capture_status, CaptureStatus::OperatorProvided { byte_len: data.len() as u64 });
        assert_eq!(store.read_cas_blob(manifest).unwrap(), data);
        let registry = fs::read(dir.join("sources.toml")).unwrap();
        let node = LineageNode {
            inputs: vec![
                (Digest32::blake3(data), InputRole::ValueSource),
                (Digest32::blake3(config), InputRole::Selection),
                (Digest32::blake3(COUNTIES), InputRole::Selection),
                (Digest32::blake3(TERMS), InputRole::Selection),
                (Digest32::blake3(&registry), InputRole::Selection),
            ],
            transform: Digest32::blake3(b"fdcare:wonder-native-capture:v1\0"),
            odbl: OdblClass::NotDerived,
        };
        assert_eq!(manifest.rights.lineage, node.digest());
        let mut encoded = Vec::new();
        node.encode_canonical(&mut encoded);
        assert_eq!(fs::read(store.cas_blob_path(node.digest())).unwrap(), encoded);
        for original in [data, config, COUNTIES, TERMS, &registry] {
            assert_eq!(fs::read(store.cas_blob_path(Digest32::blake3(original))).unwrap(), original);
        }
    }

    // Original operator paths are not replay overrides, and are not needed later.
    for file in ["config.toml", "export.tsv", "counties.txt", "terms.txt"] {
        fs::write(dir.join(file), b"replaced original input; use retained capture").unwrap();
    }
    let original = read_wonder_capture(&dir.join("store"), &dir.join("sources.toml"), records[0].canonical_digest()).unwrap();
    let revised = read_wonder_capture(&dir.join("store"), &dir.join("sources.toml"), records[1].canonical_digest()).unwrap();
    assert_eq!(original.batch.metadata, fdcare_ingest::wonder::WonderMetadata::from_toml(&first_metadata).unwrap());
    assert!(matches!(original.batch.rows()[1].population, SourceCount::Withheld));
    let changes = revised.batch.revisions_from(&original.batch).unwrap();
    assert_eq!(changes[&("01001".into(), "2026-01".into())], Revision::ObservedDelta(-1));
    assert_eq!(changes[&("01003".into(), "2026-01".into())], Revision::ProtectedOrMissing);
    assert_eq!(changes[&("01005".into(), "2026-01".into())], Revision::ProtectedOrMissing);

    let compared = revisions(&dir, records[0].canonical_digest(), records[1].canonical_digest(), "compare");
    assert_success(&compared);
    let stdout = String::from_utf8_lossy(&compared.stdout);
    assert_eq!(stdout.lines().count(), 5, "{stdout}");
    assert!(stdout.contains("\"kind\":\"observed_delta\",\"delta\":\"-1\""), "{stdout}");
    let protected = stdout.lines().find(|line| line.contains("01003")).unwrap();
    assert!(protected.contains("\"kind\":\"protected_or_missing\""));
    assert!(!protected.contains("delta") && !protected.contains("value"));
    assert!(!stdout.contains("\"before\"") && !stdout.contains("\"after\""));
    assert_eq!(fs::read(store.cas_blob_path(Digest32::blake3(&first_data))).unwrap(), first_data);
}

#[test]
fn corrupted_older_retained_inputs_block_replay_and_every_new_append() {
    for component in ["data", "metadata", "counties", "terms", "registry", "lineage", "manifest"] {
        let dir = fixture(component);
        let (config, data) = inputs(&dir, 3, "12");
        assert_success(&capture(&dir, "first"));
        inputs(&dir, 2, "11");
        assert_success(&capture(&dir, "second"));
        let records = manifests(&dir);
        let store = SnapshotStore::open(dir.join("store")).unwrap();
        let target = match component {
            "data" => store.cas_blob_path(Digest32::blake3(&data)),
            "metadata" => store.cas_blob_path(Digest32::blake3(&config)),
            "counties" => store.cas_blob_path(Digest32::blake3(COUNTIES)),
            "terms" => store.cas_blob_path(Digest32::blake3(TERMS)),
            "registry" => store.cas_blob_path(Digest32::blake3(&fs::read(dir.join("sources.toml")).unwrap())),
            "lineage" => store.cas_blob_path(records[0].rights.lineage),
            "manifest" => store.manifest_file_path("1.02", records[0].canonical_digest()),
            _ => unreachable!(),
        };
        fs::write(target, b"corrupt retained synthetic input").unwrap();
        assert_refusal(&revisions(&dir, records[0].canonical_digest(), records[1].canonical_digest(), "replay-corrupt"), "FDCARE-REF-251");
        let history = fs::read(store.history_log_path()).unwrap();
        let (_, next_data) = inputs(&dir, 1, "13");
        assert_refusal(&capture(&dir, "append-corrupt"), "FDCARE-REF-251");
        assert_eq!(fs::read(store.history_log_path()).unwrap(), history);
        assert!(!store.cas_blob_path(Digest32::blake3(&next_data)).exists());
    }
}

#[test]
fn terms_source_and_support_substitutions_do_not_reinterpret_previous_captures() {
    let dir = fixture("substitution");
    inputs(&dir, 3, "12");
    assert_success(&capture(&dir, "first"));
    let first = manifests(&dir)[0].clone();
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    let accepted_history = fs::read(store.history_log_path()).unwrap();

    let changed_terms = b"Synthetic replacement terms requiring new human review.";
    inputs(&dir, 2, "11");
    fs::write(dir.join("terms.txt"), changed_terms).unwrap();
    fs::write(dir.join("config.toml"), metadata(2, changed_terms, COUNTIES)).unwrap();
    assert_refusal(&capture(&dir, "changed-terms"), "FDCARE-REF-260");
    assert!(!store.cas_blob_path(Digest32::blake3(changed_terms)).exists());
    assert_eq!(fs::read(store.history_log_path()).unwrap(), accepted_history);

    fs::write(dir.join("terms.txt"), TERMS).unwrap();
    inputs(&dir, 2, "11");
    let registry = fs::read_to_string(dir.join("sources.toml")).unwrap();
    fs::write(dir.join("sources.toml"), registry.replace("CDC WONDER Provisional Mortality", "Synthetic substituted mortality publisher")).unwrap();
    assert_refusal(&capture(&dir, "changed-source"), "FDCARE-REF-251");
    assert_eq!(fs::read(store.history_log_path()).unwrap(), accepted_history);

    // Unrelated registry edits do not redefine this source's native interpretation.
    fs::write(dir.join("sources.toml"), format!("{registry}\n# Unrelated administrative registry edit.\n")).unwrap();
    fs::write(dir.join("counties.txt"), b"01001\n01003\n01005\n01007\n01009\n").unwrap();
    assert_refusal(&capture(&dir, "unbound-county-change"), "FDCARE-REF-251");
    fs::write(dir.join("counties.txt"), COUNTIES).unwrap();
    assert_success(&capture(&dir, "unrelated-registry-change"));
    let second = manifests(&dir)[1].clone();
    assert_success(&revisions(&dir, first.canonical_digest(), second.canonical_digest(), "original-support"));

    // Explicitly new county support can be captured, but cannot be differenced
    // against the older population of counties under the old query support.
    let changed_counties = b"01001\n01003\n01005\n01007\n01009\n";
    inputs(&dir, 1, "13");
    fs::write(dir.join("counties.txt"), changed_counties).unwrap();
    fs::write(dir.join("config.toml"), metadata(1, TERMS, changed_counties)).unwrap();
    assert_success(&capture(&dir, "explicit-new-county-support"));
    let third = manifests(&dir)[2].clone();
    assert_refusal(&revisions(&dir, second.canonical_digest(), third.canonical_digest(), "incompatible-county-support"), "FDCARE-REF-251");
    assert!(read_wonder_capture(&dir.join("store"), &dir.join("sources.toml"), first.canonical_digest()).is_ok());
}

#[test]
fn declarations_invalid_later_rows_duplicate_vintages_and_future_dates_fail_before_publication() {
    let dir = fixture("refusals");
    inputs(&dir, 2, "12");
    let undeclared = capture_command(&dir).arg("--pii-stripped").output().unwrap();
    assert_refusal(&undeclared, "FDCARE-REF-260");
    assert!(!dir.join("store").exists());
    let unstripped = capture_command(&dir).arg("--terms-confirmed").output().unwrap();
    assert_refusal(&unstripped, "FDCARE-REF-258");
    assert!(!dir.join("store").exists());
    let bad = format!("{HEADER}{}{}{QUERY}", row("01001", "12", "100000", "Unreliable"), row("01003", "8", "100000", "Unreliable"));
    fs::write(dir.join("export.tsv"), bad).unwrap();
    assert_refusal(&capture(&dir, "protected-number"), "FDCARE-REF-255");
    assert!(!dir.join("store").exists());
    inputs(&dir, 2, "12");
    assert_success(&capture(&dir, "accepted"));
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    let history = fs::read(store.history_log_path()).unwrap();
    let (_, replacement) = inputs(&dir, 2, "13");
    assert_refusal(&capture(&dir, "duplicate-vintage"), "FDCARE-REF-251");
    assert!(!store.cas_blob_path(Digest32::blake3(&replacement)).exists());
    inputs(&dir, -1, "14");
    assert_refusal(&capture(&dir, "future-vintage"), "FDCARE-REF-221");
    assert_eq!(fs::read(store.history_log_path()).unwrap(), history);
}

#[test]
fn query_edition_population_and_residence_occurrence_are_never_mixed_by_revisions() {
    for (changed, refusal) in [
        ("query", "FDCARE-REF-251"),
        ("edition", "FDCARE-REF-251"),
        ("population", "FDCARE-REF-726"),
        ("basis", "FDCARE-REF-101"),
    ] {
        let dir = fixture(changed);
        inputs(&dir, 2, "12");
        assert_success(&capture(&dir, "first"));
        let (config, data) = inputs(&dir, 1, "11");
        match changed {
            "query" => fs::write(dir.join("export.tsv"), String::from_utf8(data).unwrap().replace("All Causes", "Selected Causes")).unwrap(),
            "edition" => fs::write(dir.join("config.toml"), String::from_utf8(config).unwrap().replace("synthetic-provisional-v1", "synthetic-provisional-v2")).unwrap(),
            "population" => fs::write(dir.join("config.toml"), String::from_utf8(config).unwrap().replace("synthetic-pop-2025", "synthetic-pop-2026")).unwrap(),
            "basis" => fs::write(dir.join("config.toml"), String::from_utf8(config).unwrap().replace("residence", "occurrence")).unwrap(),
            _ => unreachable!(),
        }
        assert_success(&capture(&dir, "different-support"));
        let records = manifests(&dir);
        let store = SnapshotStore::open(dir.join("store")).unwrap();
        let history = fs::read(store.history_log_path()).unwrap();
        let comparison = revisions(&dir, records[0].canonical_digest(), records[1].canonical_digest(), "refuse-mixture");
        assert_refusal(&comparison, refusal);
        assert_eq!(fs::read(store.history_log_path()).unwrap(), history);
        if changed == "population" {
            assert_eq!(comparison.status.code(), Some(3));
            assert_eq!(records[0].pop_vintage.as_deref(), Some("synthetic-pop-2025"));
            assert_eq!(records[1].pop_vintage.as_deref(), Some("synthetic-pop-2026"));
        }
    }
}

#[cfg(unix)]
#[test]
fn symlinked_retained_input_is_never_followed() {
    use std::os::unix::fs::symlink;
    let dir = fixture("symlink");
    let (metadata, _) = inputs(&dir, 2, "12");
    assert_success(&capture(&dir, "first"));
    inputs(&dir, 1, "11");
    assert_success(&capture(&dir, "second"));
    let records = manifests(&dir);
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    let path = store.cas_blob_path(Digest32::blake3(&metadata));
    let saved = path.with_extension("saved");
    fs::rename(&path, &saved).unwrap();
    symlink(saved, path).unwrap();
    assert_refusal(&revisions(&dir, records[0].canonical_digest(), records[1].canonical_digest(), "symlink-replay"), "FDCARE-REF-251");
}

#[test]
fn altered_history_domain_cannot_disguise_a_native_capture_as_a_legacy_record() {
    let dir = fixture("history-domain");
    inputs(&dir, 3, "12");
    assert_success(&capture(&dir, "first"));
    inputs(&dir, 2, "11");
    assert_success(&capture(&dir, "second"));
    let records = manifests(&dir);
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    let mut altered = records[0].clone();
    altered.domain = "synthetic-altered-domain".into();
    let altered_line = format!("{}\n", altered.to_canonical_json());
    fs::write(store.manifest_file_path("1.02", altered.canonical_digest()), &altered_line).unwrap();
    fs::write(store.history_log_path(), format!("{altered_line}{}\n", records[1].to_canonical_json())).unwrap();
    assert_refusal(&revisions(&dir, records[0].canonical_digest(), records[1].canonical_digest(), "changed-domain-replay"), "FDCARE-REF-251");
    let history = fs::read(store.history_log_path()).unwrap();
    let (_, next_data) = inputs(&dir, 1, "13");
    assert_refusal(&capture(&dir, "changed-domain-append"), "FDCARE-REF-251");
    assert_eq!(fs::read(store.history_log_path()).unwrap(), history);
    assert!(!store.cas_blob_path(Digest32::blake3(&next_data)).exists());
}

#[test]
fn corrupt_preexisting_support_target_refuses_before_new_source_bytes_are_published() {
    let dir = fixture("support-target");
    let (metadata, data) = inputs(&dir, 2, "12");
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    let target = store.cas_blob_path(Digest32::blake3(&metadata));
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, b"corrupt preexisting synthetic metadata").unwrap();
    assert_refusal(&capture(&dir, "corrupt-target"), "FDCARE-REF-251");
    assert!(!store.cas_blob_path(Digest32::blake3(&data)).exists());
    assert!(!store.history_log_path().exists());
    assert_eq!(fs::read(target).unwrap(), b"corrupt preexisting synthetic metadata");
}
