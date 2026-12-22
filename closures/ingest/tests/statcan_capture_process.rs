//! Native Canadian captures through the executable, using labelled synthetic
//! publisher-shaped input. No test capture is a witnessed release or forecast.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::wire::{JsonValue, parse_json};
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion};
use fdcare_core::rights::{
    FreshnessState, InputRole, LicenceLane, LicenceObligation, LineageNode, OdblClass,
};
use fdcare_core::time::CivilDate;
use fdcare_ingest::snapshot::{SnapshotStore, SourceManifest};
use fdcare_ingest::statcan::{StatCanMetadata, StatCanValue};
use fdcare_ingest::statcan_capture::{read_statcan_capture, statcan_revisions};

const TERMS: &[u8] = b"Synthetic Canadian open-data attribution terms; not a live source witness.";
const HEADER: &str = "REF_DATE,GEO,DGUID,Age group,Sex,UOM,UOM_ID,SCALAR_FACTOR,SCALAR_ID,VECTOR,COORDINATE,VALUE,STATUS,SYMBOL,TERMINATED,DECIMALS\n";

fn clock_us() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_micros(),
    )
    .unwrap()
}

fn day(offset: i64) -> CivilDate {
    CivilDate::from_unix_days(clock_us().div_euclid(86_400_000_000) + offset).unwrap()
}

fn fixture(label: &str) -> PathBuf {
    let base = std::env::var_os("BUILD_SSD")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-scratch"));
    let directory = base.join(format!(
        "statcan-capture-{label}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
    ));
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("terms.txt"), TERMS).unwrap();
    let sources = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("registries/sources.toml");
    fs::copy(sources, directory.join("sources.toml")).unwrap();
    directory
}

fn inputs(dir: &Path, release: i64, count: &str) -> (Vec<u8>, Vec<u8>) {
    let end = day(-45);
    let metadata = format!(
        "[{{\"status\":\"SUCCESS\",\"object\":{{\"productId\":\"13100768\",\"cubeStartDate\":\"{}\",\"cubeEndDate\":\"{end}\",\"releaseTime\":\"{}T00:00:00Z\",\"frequencyCode\":2}}}}]",
        day(-80), day(-45 + release),
    ).into_bytes();
    let row = |vector, value: &str, status: &str| {
        format!(
            "{end},Ontario,2021A000235,All ages,Both sexes,Number,223,units,0,v{vector},1.1.{vector},{value},{status},p,,0\n",
        )
    };
    let data = format!(
        "{HEADER}{}{}{}{}{}",
        row(1, count, ""),
        row(2, "", "x"),
        row(3, "", ".."),
        row(4, "0", ""),
        row(5, "", "F")
    )
    .into_bytes();
    fs::write(dir.join("metadata.json"), &metadata).unwrap();
    fs::write(dir.join("table.csv"), &data).unwrap();
    (metadata, data)
}

fn capture_command(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
    command
        .arg("statcan-snapshot")
        .arg("--root")
        .arg(dir.join("store"))
        .arg("--sources")
        .arg(dir.join("sources.toml"))
        .arg("--metadata")
        .arg(dir.join("metadata.json"))
        .arg("--data")
        .arg(dir.join("table.csv"))
        .arg("--terms")
        .arg(dir.join("terms.txt"))
        .args(["--pop-vintage", "synthetic-population-vintage"]);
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
    let output = capture_command(dir)
        .args(["--terms-confirmed", "--pii-stripped"])
        .output()
        .unwrap();
    record(dir, label, "fdcare-ingest statcan-snapshot", &output);
    output
}

fn replay(dir: &Path, digest: Digest32, as_of: CivilDate, gate: bool, label: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
    command
        .arg("statcan-replay")
        .arg("--root")
        .arg(dir.join("store"))
        .arg("--sources")
        .arg(dir.join("sources.toml"))
        .arg("--manifest")
        .arg(digest.to_hex())
        .arg("--as-of")
        .arg(as_of.to_string());
    if gate {
        command.arg("--gate-eligible");
    }
    let output = command.output().unwrap();
    record(dir, label, "fdcare-ingest statcan-replay", &output);
    output
}

fn revisions(dir: &Path, from: Digest32, to: Digest32, label: &str) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"))
        .arg("statcan-revisions")
        .arg("--root")
        .arg(dir.join("store"))
        .arg("--sources")
        .arg(dir.join("sources.toml"))
        .arg("--from")
        .arg(from.to_hex())
        .arg("--to")
        .arg(to.to_hex())
        .output()
        .unwrap();
    record(dir, label, "fdcare-ingest statcan-revisions", &output);
    output
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_refusal(output: &Output, code: &str) {
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.contains(code), "{text}");
    for field in ["\"vector\"", "\"delta\"", "\"count\"", "Ontario"] {
        assert!(!text.contains(field), "partial rows escaped: {text}");
    }
}

fn manifests(dir: &Path) -> Vec<SourceManifest> {
    SnapshotStore::open(dir.join("store"))
        .unwrap()
        .load_history()
        .unwrap()
}

#[test]
fn capture_preserves_all_original_inputs_and_reopens_signed_revisions() {
    let dir = fixture("roundtrip");
    let (first_meta, first_data) = inputs(&dir, 1, "12");
    let before = clock_us();
    let output = capture(&dir, "first");
    let after = clock_us();
    assert_success(&output);
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"witnessed\":false"));
    let (second_meta, second_data) = inputs(&dir, 2, "11");
    assert_success(&capture(&dir, "second"));
    let records = manifests(&dir);
    assert_eq!(records.len(), 2);
    assert!((before..=after).contains(&records[0].fetched.as_micros()));
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    let registry = fs::read(dir.join("sources.toml")).unwrap();
    for (manifest, metadata, data) in [
        (&records[0], first_meta.as_slice(), first_data.as_slice()),
        (&records[1], second_meta.as_slice(), second_data.as_slice()),
    ] {
        assert_eq!(manifest.wire_version, ManifestVersion::V2);
        assert_eq!(manifest.lane, LicenceLane::CoreT0T1);
        assert_eq!(manifest.source_id, "1.22");
        assert!(manifest.resolver.is_none());
        assert_eq!(
            manifest.pop_vintage.as_deref(),
            Some("synthetic-population-vintage")
        );
        assert_eq!(manifest.content_sha256, Sha256::digest(data));
        assert_eq!(
            manifest.capture_status,
            CaptureStatus::OperatorProvided {
                byte_len: data.len() as u64
            }
        );
        assert!(
            manifest
                .rights
                .obligations
                .contains(&LicenceObligation::Attribution {
                    text: Digest32::blake3(TERMS)
                })
        );
        let node = LineageNode {
            inputs: vec![
                (Digest32::blake3(data), InputRole::ValueSource),
                (Digest32::blake3(metadata), InputRole::Selection),
                (Digest32::blake3(TERMS), InputRole::Selection),
                (Digest32::blake3(&registry), InputRole::Selection),
            ],
            transform: Digest32::blake3(b"fdcare:statcan-native-capture:v1\0"),
            odbl: OdblClass::NotDerived,
        };
        assert_eq!(manifest.rights.lineage, node.digest());
        let mut encoded = Vec::new();
        node.encode_canonical(&mut encoded);
        assert_eq!(
            fs::read(store.cas_blob_path(node.digest())).unwrap(),
            encoded
        );
        for bytes in [data, metadata, TERMS, registry.as_slice()] {
            assert_eq!(
                fs::read(store.cas_blob_path(Digest32::blake3(bytes))).unwrap(),
                bytes
            );
        }
    }
    for file in ["metadata.json", "table.csv", "terms.txt"] {
        fs::write(
            dir.join(file),
            b"replacement inputs must not affect a retained capture",
        )
        .unwrap();
    }
    let old = read_statcan_capture(
        &dir.join("store"),
        &dir.join("sources.toml"),
        records[0].canonical_digest(),
    )
    .unwrap();
    assert_eq!(
        old.batch.metadata,
        StatCanMetadata::parse(&first_meta).unwrap()
    );
    assert_eq!(
        old.batch.observation("v1", day(-45)).unwrap().value,
        StatCanValue::Observed(12)
    );
    assert_eq!(
        old.batch.observation("v2", day(-45)).unwrap().value,
        StatCanValue::Suppressed
    );
    assert_eq!(
        old.batch.observation("v3", day(-45)).unwrap().value,
        StatCanValue::MissingPeriod
    );
    assert_eq!(
        old.batch.observation("v4", day(-45)).unwrap().value,
        StatCanValue::Observed(0)
    );
    let compared = revisions(
        &dir,
        records[0].canonical_digest(),
        records[1].canonical_digest(),
        "signed",
    );
    assert_success(&compared);
    let text = String::from_utf8_lossy(&compared.stdout);
    assert_eq!(text.lines().count(), 2, "{text}");
    assert!(text.contains("\"before\":12,\"after\":11,\"delta\":\"-1\""));
    assert!(!text.contains("v2") && !text.contains("v3") && !text.contains("v5"));
    assert_success(&replay(
        &dir,
        records[0].canonical_digest(),
        day(0),
        false,
        "old-replay",
    ));
    assert_refusal(
        &revisions(
            &dir,
            records[1].canonical_digest(),
            records[0].canonical_digest(),
            "backward",
        ),
        "FDCARE-REF-251",
    );
}

#[test]
fn revision_report_exposes_full_source_changes_and_both_capture_provenances() {
    let dir = fixture("complete-revisions");
    let row = |date, vector, value: &str, status: &str, symbol: &str, terminated: &str| {
        format!(
            "{date},Ontario,2021A000235,All ages,Both sexes,Number,223,units,0,v{vector},1.1.{vector},{value},{status},{symbol},{terminated},0\n"
        )
    };
    let (first_meta, data) = inputs(&dir, 1, "12");
    let first_data = format!(
        "{}{}{}{}",
        String::from_utf8(data).unwrap(),
        row(day(-52), 1, "4", "", "", ""),
        row(day(-45), 6, "17", "E", "p", ""),
        row(day(-45), 7, "31", "", "", ""),
    );
    fs::write(dir.join("table.csv"), &first_data).unwrap();
    assert_success(&capture(&dir, "first"));
    let (metadata, data) = inputs(&dir, 9, "11");
    let second_meta = String::from_utf8(metadata).unwrap().replace(
        &format!("\"cubeEndDate\":\"{}\"", day(-45)),
        &format!("\"cubeEndDate\":\"{}\"", day(-38)),
    );
    let second_data = format!(
        "{}{}{}{}",
        String::from_utf8(data)
            .unwrap()
            .replace(",v2,1.1.2,,x,", ",v2,1.1.2,25,,")
            .replace(",v4,1.1.4,0,,", ",v4,1.1.4,,x,")
            .replace(",v5,1.1.5,,F,", ",v5,1.1.5,0,0s,"),
        row(day(-45), 6, "17", "A", "r", "t"),
        row(day(-45), 8, "", "..", "", ""),
        row(day(-38), 1, "18", "", "p", ""),
    );
    fs::write(dir.join("metadata.json"), &second_meta).unwrap();
    fs::write(dir.join("table.csv"), &second_data).unwrap();
    assert_success(&capture(&dir, "second"));
    let records = manifests(&dir);
    let from = records[0].canonical_digest();
    let to = records[1].canonical_digest();
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    let history = fs::read(store.history_log_path()).unwrap();
    let output = revisions(&dir, from, to, "complete");
    assert_success(&output);
    let rows: Vec<_> = std::str::from_utf8(&output.stdout)
        .unwrap()
        .lines()
        .map(|line| parse_json(line).unwrap())
        .collect();
    let header = rows[0].as_object().unwrap();
    assert_eq!(header["source_id"].as_str(), Some("1.22"));
    assert_eq!(header["witnessed"], JsonValue::Bool(false));
    assert_eq!(header["observation_count"].as_i64(), Some(9));
    assert_eq!(header["compared_observation_count"].as_i64(), Some(10));
    assert_eq!(header["unchanged_observation_count"].as_i64(), Some(1));
    assert_eq!(header["observed_revision_count"].as_i64(), Some(1));
    assert_eq!(rows.len(), 10);
    for (key, manifest, metadata, data) in [
        (
            "from_capture",
            &records[0],
            first_meta.as_slice(),
            first_data.as_bytes(),
        ),
        (
            "to_capture",
            &records[1],
            second_meta.as_bytes(),
            second_data.as_bytes(),
        ),
    ] {
        let provenance = header[key].as_object().unwrap();
        assert_eq!(
            provenance["fetched_at_micros"].as_i64(),
            Some(manifest.fetched.as_micros())
        );
        assert_eq!(
            provenance["release_at_micros"].as_i64(),
            Some(
                StatCanMetadata::parse(metadata)
                    .unwrap()
                    .release_at
                    .as_micros()
            )
        );
        for (field, digest) in [
            ("source_digest", Digest32::blake3(data)),
            ("metadata_digest", Digest32::blake3(metadata)),
            ("interpretation_digest", manifest.rights.lineage),
        ] {
            assert_eq!(provenance[field].as_str(), Some(digest.to_hex().as_str()));
        }
        assert_eq!(provenance["observation_count"].as_i64(), Some(8));
        assert_eq!(
            provenance["data_vintage"].as_str(),
            Some(manifest.data_vintage.as_str())
        );
        assert_eq!(
            provenance["terms_sha256"].as_str(),
            Some(Sha256::digest(TERMS).to_hex().as_str())
        );
    }
    let changes: BTreeMap<_, _> = rows[1..]
        .iter()
        .map(|value| {
            let object = value.as_object().unwrap();
            (
                (
                    object["vector"].as_str().unwrap(),
                    object["reference_date"].as_str().unwrap(),
                ),
                object,
            )
        })
        .collect();
    let date = day(-45).to_string();
    let change = |vector| changes[&(vector, date.as_str())];
    assert_eq!(change("v1")["delta"].as_str(), Some("-1"));
    assert_eq!(change("v2")["before"], JsonValue::Null);
    assert_eq!(change("v2")["after"].as_i64(), Some(25));
    assert_eq!(change("v4")["before"].as_i64(), Some(0));
    assert_eq!(change("v4")["after"], JsonValue::Null);
    for (vector, before, after) in [
        ("v2", "suppressed", "observed"),
        ("v4", "observed", "suppressed"),
        ("v5", "too-unreliable", "rounded-zero"),
    ] {
        assert_eq!(change(vector)["delta"], JsonValue::Null);
        assert_eq!(
            change(vector)["before_observation"].as_object().unwrap()["status"].as_str(),
            Some(before)
        );
        assert_eq!(
            change(vector)["after_observation"].as_object().unwrap()["status"].as_str(),
            Some(after)
        );
    }
    assert_eq!(change("v5")["after"], JsonValue::Null);
    assert_eq!(change("v6")["delta"].as_str(), Some("0"));
    let revised = change("v6")["after_observation"].as_object().unwrap();
    for (field, value) in [
        ("geography", "Ontario"),
        ("dguid", "2021A000235"),
        ("age_group", "All ages"),
        ("sex", "Both sexes"),
        ("coordinate", "1.1.6"),
        ("quality", "A"),
        ("symbol", "r"),
    ] {
        assert_eq!(revised[field].as_str(), Some(value));
    }
    assert_eq!(revised["terminated"], JsonValue::Bool(true));
    for (vector, date, kind) in [
        ("v1", day(-52), "disappeared"),
        ("v1", day(-38), "published"),
        ("v7", day(-45), "disappeared"),
        ("v8", day(-45), "published"),
    ] {
        let observation = changes[&(vector, date.to_string().as_str())];
        assert_eq!(observation["kind"].as_str(), Some(kind));
        assert_eq!(observation["delta"], JsonValue::Null);
        let absent = if kind == "published" {
            "before_observation"
        } else {
            "after_observation"
        };
        assert_eq!(observation[absent], JsonValue::Null);
    }
    assert!(!changes.contains_key(&("v3", date.as_str())));
    let numeric =
        statcan_revisions(&dir.join("store"), &dir.join("sources.toml"), from, to).unwrap();
    assert_eq!(numeric.len(), 1);
    assert_eq!(numeric[0].delta, -1);
    assert_eq!(revisions(&dir, from, to, "repeat").stdout, output.stdout);
    assert_eq!(fs::read(store.history_log_path()).unwrap(), history);
}

#[test]
fn replay_keeps_source_clock_staleness_and_never_backdates_capture_availability() {
    let dir = fixture("stale");
    inputs(&dir, 1, "12");
    assert_success(&capture(&dir, "capture"));
    let original = manifests(&dir).remove(0);
    assert_eq!(original.freshness, FreshnessState::Current);
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    let history = fs::read(store.history_log_path()).unwrap();
    let digest = original.canonical_digest();
    let boundary = replay(&dir, digest, day(0), false, "day-45");
    assert_success(&boundary);
    assert!(String::from_utf8_lossy(&boundary.stdout).contains("\"silent_days\":45"));
    let stale = replay(&dir, digest, day(1), false, "day-46");
    assert_eq!(stale.status.code(), Some(4));
    let text = String::from_utf8_lossy(&stale.stdout);
    assert!(text.contains("\"freshness_state\":\"Stale\""));
    assert!(text.contains("\"silent_days\":46"));
    assert_eq!(text.lines().count(), 6);
    let gated = replay(&dir, digest, day(1), true, "stale-gate");
    assert_refusal(&gated, "FDCARE-REF-234");
    assert_eq!(gated.status.code(), Some(6));
    assert_refusal(
        &replay(&dir, digest, day(-1), false, "before-capture"),
        "FDCARE-REF-234",
    );
    assert_eq!(fs::read(store.history_log_path()).unwrap(), history);
    assert_eq!(
        manifests(&dir)[0],
        original,
        "reads do not rewrite stored freshness"
    );
}

#[test]
fn every_retained_input_is_authenticated_before_replay_or_append() {
    for component in [
        "data", "metadata", "terms", "registry", "lineage", "manifest",
    ] {
        let dir = fixture(component);
        let (metadata, data) = inputs(&dir, 1, "12");
        assert_success(&capture(&dir, "first"));
        inputs(&dir, 2, "11");
        assert_success(&capture(&dir, "second"));
        let records = manifests(&dir);
        let store = SnapshotStore::open(dir.join("store")).unwrap();
        let target = match component {
            "data" => store.cas_blob_path(Digest32::blake3(&data)),
            "metadata" => store.cas_blob_path(Digest32::blake3(&metadata)),
            "terms" => store.cas_blob_path(Digest32::blake3(TERMS)),
            "registry" => store.cas_blob_path(Digest32::blake3(
                &fs::read(dir.join("sources.toml")).unwrap(),
            )),
            "lineage" => store.cas_blob_path(records[0].rights.lineage),
            "manifest" => store.manifest_file_path("1.22", records[0].canonical_digest()),
            _ => unreachable!(),
        };
        fs::write(target, b"corrupt retained synthetic input").unwrap();
        assert_refusal(
            &replay(
                &dir,
                records[1].canonical_digest(),
                day(0),
                false,
                "corrupt-old",
            ),
            "FDCARE-REF-251",
        );
        assert_refusal(
            &revisions(
                &dir,
                records[0].canonical_digest(),
                records[1].canonical_digest(),
                "corrupt-difference",
            ),
            "FDCARE-REF-251",
        );
        let history = fs::read(store.history_log_path()).unwrap();
        let (_, next) = inputs(&dir, 3, "13");
        assert_refusal(&capture(&dir, "corrupt-append"), "FDCARE-REF-251");
        assert_eq!(fs::read(store.history_log_path()).unwrap(), history);
        assert!(!store.cas_blob_path(Digest32::blake3(&next)).exists());
    }
}

#[test]
fn terms_and_source_rebinding_refuse_before_publishing_new_observations() {
    let dir = fixture("binding");
    inputs(&dir, 1, "12");
    assert_success(&capture(&dir, "first"));
    let first = manifests(&dir).remove(0);
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    let history = fs::read(store.history_log_path()).unwrap();
    let (_, next) = inputs(&dir, 2, "11");
    fs::write(dir.join("terms.txt"), b"Synthetic changed reuse terms").unwrap();
    assert_refusal(&capture(&dir, "terms-drift"), "FDCARE-REF-260");
    assert!(!store.cas_blob_path(Digest32::blake3(&next)).exists());
    fs::write(dir.join("terms.txt"), TERMS).unwrap();
    let source = fs::read_to_string(dir.join("sources.toml")).unwrap();
    fs::write(
        dir.join("sources.toml"),
        source.replace(
            "StatCan 13-10-0768-01 Provisional weekly deaths",
            "Synthetic substituted table",
        ),
    )
    .unwrap();
    assert_refusal(&capture(&dir, "substituted-source"), "FDCARE-REF-251");
    assert_refusal(
        &replay(
            &dir,
            first.canonical_digest(),
            day(0),
            false,
            "substituted-replay",
        ),
        "FDCARE-REF-251",
    );
    assert_eq!(fs::read(store.history_log_path()).unwrap(), history);
    assert!(!store.cas_blob_path(Digest32::blake3(&next)).exists());
    fs::write(
        dir.join("sources.toml"),
        format!("{source}\n# Unrelated administrative edit.\n"),
    )
    .unwrap();
    assert_success(&capture(&dir, "administrative-edit"));
    assert_success(&replay(
        &dir,
        first.canonical_digest(),
        day(0),
        false,
        "original-identity",
    ));
}

#[test]
fn declarations_invalid_cells_duplicates_and_future_releases_never_publish_payloads() {
    let dir = fixture("refusals");
    inputs(&dir, 1, "12");
    assert_refusal(
        &capture_command(&dir)
            .arg("--pii-stripped")
            .output()
            .unwrap(),
        "FDCARE-REF-260",
    );
    assert_refusal(
        &capture_command(&dir)
            .arg("--terms-confirmed")
            .output()
            .unwrap(),
        "FDCARE-REF-258",
    );
    assert!(!dir.join("store").exists());
    let data = fs::read_to_string(dir.join("table.csv")).unwrap();
    fs::write(dir.join("table.csv"), data.replace(",,x,p,,", ",7,x,p,,")).unwrap();
    assert_refusal(&capture(&dir, "numeric-confidential"), "FDCARE-REF-251");
    assert!(!dir.join("store").exists());
    inputs(&dir, 1, "12");
    assert_success(&capture(&dir, "accepted"));
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    let history = fs::read(store.history_log_path()).unwrap();
    let (_, duplicate) = inputs(&dir, 1, "13");
    assert_refusal(&capture(&dir, "duplicate"), "FDCARE-REF-251");
    assert!(!store.cas_blob_path(Digest32::blake3(&duplicate)).exists());
    let (_, future) = inputs(&dir, 46, "14");
    assert_refusal(&capture(&dir, "future-release"), "FDCARE-REF-251");
    assert!(!store.cas_blob_path(Digest32::blake3(&future)).exists());
    assert_eq!(fs::read(store.history_log_path()).unwrap(), history);
}

#[cfg(unix)]
#[test]
fn symlinked_retained_metadata_never_reinterprets_a_capture() {
    use std::os::unix::fs::symlink;
    let dir = fixture("symlink");
    let (metadata, _) = inputs(&dir, 1, "12");
    assert_success(&capture(&dir, "first"));
    let first = manifests(&dir).remove(0);
    let store = SnapshotStore::open(dir.join("store")).unwrap();
    let path = store.cas_blob_path(Digest32::blake3(&metadata));
    let saved = path.with_extension("saved");
    fs::rename(&path, &saved).unwrap();
    symlink(saved, path).unwrap();
    assert_refusal(
        &replay(&dir, first.canonical_digest(), day(0), false, "symlink"),
        "FDCARE-REF-251",
    );
}

#[test]
fn changed_series_support_is_preserved_but_cannot_be_subtracted() {
    let dir = fixture("support");
    inputs(&dir, 1, "12");
    assert_success(&capture(&dir, "first"));
    inputs(&dir, 2, "11");
    let data = fs::read_to_string(dir.join("table.csv")).unwrap();
    fs::write(
        dir.join("table.csv"),
        data.replace("Ontario", "Quebec")
            .replace("2021A000235", "2021A000224"),
    )
    .unwrap();
    assert_success(&capture(&dir, "new-support"));
    let records = manifests(&dir);
    assert_refusal(
        &revisions(
            &dir,
            records[0].canonical_digest(),
            records[1].canonical_digest(),
            "no-mixture",
        ),
        "FDCARE-REF-251",
    );
}

#[test]
fn paused_capture_stays_stale_until_a_new_release_advances_coverage() {
    let dir = fixture("coverage-recovery");
    let (_, data) = inputs(&dir, 1, "12");
    let metadata = format!(
        "[{{\"status\":\"SUCCESS\",\"object\":{{\"productId\":\"13100768\",\"cubeStartDate\":\"{}\",\"cubeEndDate\":\"{}\",\"releaseTime\":\"{}T00:00:00Z\",\"frequencyCode\":2}}}}]",
        day(-120),
        day(-90),
        day(-89),
    );
    fs::write(dir.join("metadata.json"), metadata).unwrap();
    fs::write(
        dir.join("table.csv"),
        String::from_utf8(data)
            .unwrap()
            .replace(&day(-45).to_string(), &day(-90).to_string()),
    )
    .unwrap();
    assert_success(&capture(&dir, "paused-capture"));
    let first = manifests(&dir).remove(0);
    assert_eq!(first.freshness, FreshnessState::Stale { silent_days: 90 });
    let paused = replay(&dir, first.canonical_digest(), day(0), false, "paused-read");
    assert_eq!(paused.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&paused.stdout).contains("\"silent_days\":90"));
    assert_refusal(&capture(&dir, "poll-does-not-refresh"), "FDCARE-REF-251");

    let (metadata, _) = inputs(&dir, 45, "11");
    let advanced = String::from_utf8(metadata).unwrap().replace(
        &format!("\"cubeEndDate\":\"{}\"", day(-45)),
        &format!("\"cubeEndDate\":\"{}\"", day(-1)),
    );
    fs::write(dir.join("metadata.json"), advanced).unwrap();
    assert_success(&capture(&dir, "new-release"));
    let records = manifests(&dir);
    assert_eq!(
        records[0], first,
        "source recovery never rewrites old snapshots"
    );
    assert_eq!(records[1].freshness, FreshnessState::Current);
    let recovered = replay(
        &dir,
        records[1].canonical_digest(),
        day(0),
        false,
        "recovered",
    );
    assert_success(&recovered);
    assert!(String::from_utf8_lossy(&recovered.stdout).contains("\"silent_days\":1"));
}
