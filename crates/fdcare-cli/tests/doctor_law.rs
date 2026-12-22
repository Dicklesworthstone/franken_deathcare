//! Real CLI diagnostics over immutable source captures. Invented text and receipt
//! fixtures never assert that a live statute fetch took place.
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use fdcare_cli::envelope::{Envelope, JsonObject, VerifyOptions, parse_dc_instant_rfc3339};
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::registry::source_watch::source_identity;
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion, SourceManifest};
use fdcare_core::rights::{FreshnessState, SourceRights};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_law::{
    NonEmpty, build_tx_assumed_holding_edition, decode_fmt_edition_1, encode_fmt_edition_1,
};

static NEXT_FIXTURE: AtomicUsize = AtomicUsize::new(0);
const EPOCH: i64 = 1_795_996_800; // 2026-11-30T00:00:00Z; fixed only in these fixtures.

struct Fixture {
    root: PathBuf,
    registry: PathBuf,
    store: PathBuf,
    sources: Vec<(String, Vec<u8>)>,
    source_urls: BTreeMap<String, String>,
}

impl Fixture {
    fn new() -> Self {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let root = repo.join("target/test-tmp").join(format!(
            "doctor-law-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        let registry = root.join("registries");
        let store = root.join("snapshots");
        fs::create_dir_all(registry.join("editions")).unwrap();
        fs::create_dir_all(&store).unwrap();
        let mut edition = build_tx_assumed_holding_edition().unwrap();
        let mut citations = edition.sources.as_slice().to_vec();
        let mut registry_text = String::new();
        let mut sources = Vec::new();
        let mut source_urls = BTreeMap::new();
        for (index, citation) in citations.iter_mut().enumerate() {
            let source = format!("synthetic-law-source-{index}");
            let bytes = format!("synthetic original statute text for source {index}").into_bytes();
            citation.source_hash = Digest32::blake3(&bytes);
            registry_text.push_str(&format!("[[source]]\nid=\"{source}\"\nname=\"Synthetic law source\"\npublisher=\"Offline test\"\ntier=\"T0\"\ndisposition=\"Admitted\"\naccess=\"operator-controlled\"\nverification=\"U\"\nstatus=\"active\"\nmilestone=\"M0\"\nsource_url=\"{}\"\ncadence_days=7\nwatched_by=[\"{}\"]\n", citation.source_url, edition.id.as_str()));
            source_urls.insert(source.clone(), citation.source_url.clone());
            sources.push((source, bytes));
        }
        edition.sources = NonEmpty::new(citations).unwrap();
        fs::write(registry.join("sources.toml"), registry_text).unwrap();
        fs::write(
            registry.join("editions/holding.toml"),
            encode_fmt_edition_1(&edition).unwrap(),
        )
        .unwrap();
        // The detailed component now also verifies the persisted law pack. Keep this source
        // fixture Assumed, and provide its actual reserved/kernel/coverage registries.
        for name in ["reserved_acts.toml", "interlocks.toml", "kernels.toml", "lifts.toml"] {
            fs::copy(repo.join("registries").join(name), registry.join(name)).unwrap();
        }
        let reserved = fdcare_law::ReservedLawRegistry::from_toml(
            &fs::read_to_string(registry.join("reserved_acts.toml")).unwrap(),
            &fs::read_to_string(registry.join("interlocks.toml")).unwrap(),
        ).unwrap();
        let editions = fdcare_law::EditionSet::from_editions(vec![edition]).unwrap();
        let coverage = fdcare_law::CoverageMap::build_from_registries(
            &editions, &reserved, &mut fdcare_law::NullLawTraceSink,
        ).unwrap();
        fs::write(registry.join("coverage.toml"), coverage.to_canonical_toml()).unwrap();
        let fixture = Self {
            root,
            registry,
            store,
            sources,
            source_urls,
        };
        for (index, (source, bytes)) in fixture.sources.iter().enumerate() {
            fixture.capture(source, bytes, index as i64);
        }
        fixture
    }

    fn capture(&self, source: &str, bytes: &[u8], second: i64) -> SourceManifest {
        let mut manifest = SourceManifest::from_json_line(include_str!("../../../data/snapshots/week1/manifests/2.04/e279959ed49f4cf9f1826937f52f7764221b33d5600ff76045dcecd3b0391c1e.jsonl")).unwrap();
        manifest.source_id = source.into();
        manifest.tape_lane = "law-source-watch".into();
        manifest.domain = "law".into();
        manifest.pull_date_utc = CivilDate::new(2026, 11, 30).unwrap();
        manifest.fetched = DcInstant::from_secs(EPOCH + second).unwrap();
        manifest.data_vintage = format!("fixture-{second}");
        manifest.cas_blake3 = Digest32::blake3(bytes);
        manifest.content_sha256 = Sha256::digest(bytes);
        manifest.terms_sha256 = Sha256::digest(b"synthetic fixture terms");
        manifest.rights = SourceRights::public_core(
            source_identity(source, self.source_urls.get(source).unwrap()),
            Digest32::blake3(b"synthetic fixture terms"),
        );
        manifest.freshness = FreshnessState::Current;
        manifest.capture_status = CaptureStatus::Fixture {
            fixture_id: "doctor-law-synthetic".into(),
            byte_len: bytes.len() as u64,
        };
        self.persist(&manifest, Some(bytes));
        manifest
    }

    fn persist(&self, manifest: &SourceManifest, bytes: Option<&[u8]>) {
        let text = format!("{}\n", manifest.to_canonical_json());
        let manifest_dir = self.store.join("manifests").join(&manifest.source_id);
        fs::create_dir_all(&manifest_dir).unwrap();
        fs::write(
            manifest_dir.join(format!("{}.jsonl", manifest.canonical_digest())),
            &text,
        )
        .unwrap();
        if let Some(bytes) = bytes {
            let hex = manifest.cas_blake3.to_hex();
            let directory = self.store.join("cas/blake3").join(&hex[..2]);
            fs::create_dir_all(&directory).unwrap();
            fs::write(directory.join(hex), bytes).unwrap();
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.store.join("snapshot_history.jsonl"))
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }

    fn invoke(&self, extra: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fdcare"))
            .env_clear()
            .env("FDCARE_REGISTRIES_DIR", &self.registry)
            .env("FDCARE_LAW_SNAPSHOT_ROOT", &self.store)
            .env("SOURCE_DATE_EPOCH", (EPOCH + 100).to_string())
            .args(["doctor", "--component", "law_pack", "--json"])
            .args(extra)
            .output()
            .unwrap()
    }
}

/// Source health remains an independent assertion. Every fixture edition in this suite is
/// Assumed/Synthetic, so the combined law-pack diagnostic must stay degraded even when its
/// source bytes, history and cadence are all healthy.
fn doctor(output: &Output, source_exit: i32) -> JsonObject {
    assert_eq!(
        output.status.code(),
        Some(4),
        "{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let envelope = Envelope::decode_and_verify(
        std::str::from_utf8(&output.stdout).unwrap().trim(),
        &VerifyOptions { require_certificate: true, ..Default::default() },
    ).unwrap();
    let report = envelope.data().get("doctor").unwrap().as_object().unwrap().clone();
    assert_eq!(report.get("source_status").unwrap().as_str(),
        Some(if source_exit == 0 { "healthy" } else { "degraded" }));
    let verification = report.get("verification").unwrap().as_object().unwrap();
    assert_ne!(verification.get("status").unwrap().as_str(), Some("healthy"));
    assert_eq!(envelope.flags().to_canonical_json().matches(":false").count(), 12);
    report
}

/// The microsecond at which the process read its clock, from the sealed envelope.
fn law_clock(output: &Output) -> i64 {
    let envelope = Envelope::decode_and_verify(
        std::str::from_utf8(&output.stdout).unwrap().trim(),
        &VerifyOptions { require_certificate: true, ..Default::default() },
    )
    .unwrap();
    let as_of = envelope.anchor().as_of.clone().unwrap();
    parse_dc_instant_rfc3339(&as_of, "law_clock").unwrap().as_micros()
}

#[test]
fn doctor_lists_changed_source_and_restoration_without_mutating_editions() {
    let fixture = Fixture::new();
    let original_edition = fs::read(fixture.registry.join("editions/holding.toml")).unwrap();
    let healthy = doctor(&fixture.invoke(&[]), 0);
    assert!(
        healthy
            .get("changes")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(healthy.get("source_checks").unwrap().as_str(), Some("3"));
    assert_eq!(
        healthy.get("capture_origin").unwrap().as_str(),
        Some("immutable_snapshot_store")
    );
    for source in healthy.get("sources").unwrap().as_array().unwrap() {
        assert_eq!(
            source
                .as_object()
                .unwrap()
                .get("capture_kind")
                .unwrap()
                .as_str(),
            Some("Fixture")
        );
    }
    let (source, bytes) = &fixture.sources[1];
    fixture.capture(source, b"synthetic amended law text", 20);
    let changed = doctor(&fixture.invoke(&[]), 4);
    let changes = changed.get("changes").unwrap().as_array().unwrap();
    assert_eq!(changes.len(), 1);
    let row = changes[0].as_object().unwrap();
    assert_eq!(row.get("source").unwrap().as_str(), Some(source.as_str()));
    assert_eq!(
        row.get("pinned_digest").unwrap().as_str(),
        Some(Digest32::blake3(bytes).to_hex().as_str())
    );
    assert_eq!(
        row.get("current_digest").unwrap().as_str(),
        Some(
            Digest32::blake3(b"synthetic amended law text")
                .to_hex()
                .as_str()
        )
    );
    assert_eq!(
        row.get("original_replayable").unwrap().as_bool(),
        Some(true)
    );
    for key in [
        "automatic_edition_review",
        "shadow_packets_invalidated",
        "independent_verification_supplied",
        "terms_confirmation_supplied",
        "new_capture_performed",
    ] {
        assert_eq!(changed.get(key).unwrap().as_bool(), Some(false));
    }
    fixture.capture(source, bytes, 30);
    assert!(
        doctor(&fixture.invoke(&[]), 0)
            .get("changes")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        fs::read(fixture.registry.join("editions/holding.toml")).unwrap(),
        original_edition
    );
    let hex = Digest32::blake3(bytes).to_hex();
    assert_eq!(
        fs::read(fixture.store.join("cas/blake3").join(&hex[..2]).join(hex)).unwrap(),
        *bytes
    );
}

#[test]
fn missing_newest_capture_does_not_restore_a_healthy_old_source() {
    let fixture = Fixture::new();
    let mut missing = fixture.capture(&fixture.sources[0].0, b"synthetic intermediate text", 20);
    missing.fetched = DcInstant::from_secs(EPOCH + 21).unwrap();
    missing.cas_blake3 = Digest32::blake3(b"");
    missing.content_sha256 = Sha256::digest(b"");
    missing.capture_status = CaptureStatus::Missing {
        reason: "synthetic unavailable source".into(),
        operator_bead: None,
    };
    fixture.persist(&missing, None);
    let report = doctor(&fixture.invoke(&[]), 4);
    assert_eq!(report.get("missing_count").unwrap().as_str(), Some("1"));
    assert_eq!(report.get("changed_count").unwrap().as_str(), Some("0"));
}

#[test]
fn default_historical_archive_proves_replay_without_claiming_a_current_capture() {
    let output = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .env("SOURCE_DATE_EPOCH", (EPOCH + 2 * 86_400).to_string())
        .args(["doctor", "--component", "law_pack", "--json"])
        .output()
        .unwrap();
    let report = doctor(&output, 4);
    assert_eq!(
        report.get("capture_origin").unwrap().as_str(),
        Some("historical_tx_archive")
    );
    assert_eq!(report.get("changed_count").unwrap().as_str(), Some("0"));
    assert_eq!(
        report.get("original_unavailable_count").unwrap().as_str(),
        Some("0")
    );
    assert_eq!(report.get("missing_count"), report.get("source_checks"));
    let sources = report.get("sources").unwrap().as_array().unwrap();
    assert!(!sources.is_empty());
    for source in sources {
        let source = source.as_object().unwrap();
        assert_eq!(source.get("state").unwrap().as_str(), Some("Missing"));
        assert_eq!(
            source.get("original_replayable").unwrap().as_bool(),
            Some(true)
        );
    }
}

#[test]
fn source_capture_corruption_refuses_instead_of_reporting_current() {
    let fixture = Fixture::new();
    let hex = Digest32::blake3(&fixture.sources[0].1).to_hex();
    fs::write(
        fixture.store.join("cas/blake3").join(&hex[..2]).join(hex),
        b"synthetic tampering",
    )
    .unwrap();
    let output = fixture.invoke(&[]);
    assert_eq!(output.status.code(), Some(8));
    assert!(String::from_utf8_lossy(&output.stdout).contains("FDCARE-REF-251"));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("synthetic tampering"));
}

#[test]
fn future_and_inconsistent_capture_times_refuse_instead_of_using_a_healthy_old_capture() {
    let fixture = Fixture::new();
    fixture.capture(&fixture.sources[0].0, b"synthetic future amendment", 101);
    let output = fixture.invoke(&[]);
    assert_eq!(output.status.code(), Some(8));
    assert!(String::from_utf8_lossy(&output.stdout).contains("FDCARE-REF-251"));

    let fixture = Fixture::new();
    let mut inconsistent = fixture.capture(&fixture.sources[0].0, &fixture.sources[0].1, 20);
    inconsistent.pull_date_utc = CivilDate::new(2026, 12, 1).unwrap();
    fixture.persist(&inconsistent, None);
    let output = fixture.invoke(&[]);
    assert_eq!(output.status.code(), Some(8));
    assert!(String::from_utf8_lossy(&output.stdout).contains("FDCARE-REF-251"));
}

#[test]
fn v2_manifest_identity_and_history_framing_are_exact_bytes() {
    for corrupt_manifest in [true, false] {
        let fixture = Fixture::new();
        let mut current = fixture.capture(&fixture.sources[0].0, &fixture.sources[0].1, 20);
        current.wire_version = ManifestVersion::V2;
        current.fetched = DcInstant::from_secs(EPOCH + 21).unwrap();
        fixture.persist(&current, None);
        doctor(&fixture.invoke(&[]), 0);
        if corrupt_manifest {
            let path = fixture
                .store
                .join("manifests")
                .join(&current.source_id)
                .join(format!("{}.jsonl", current.canonical_digest()));
            OpenOptions::new()
                .append(true)
                .open(path)
                .unwrap()
                .write_all(b"\n")
                .unwrap();
        } else {
            let path = fixture.store.join("snapshot_history.jsonl");
            let file = OpenOptions::new().write(true).open(path).unwrap();
            file.set_len(file.metadata().unwrap().len() - 1).unwrap();
        }
        let output = fixture.invoke(&[]);
        assert_eq!(output.status.code(), Some(8));
        assert!(String::from_utf8_lossy(&output.stdout).contains("FDCARE-REF-251"));
    }
}

#[test]
fn current_v2_source_identity_refuses_coherent_url_or_source_id_substitution() {
    for substitute_id in [false, true] {
        let fixture = Fixture::new();
        let (source, bytes) = &fixture.sources[0];
        let mut current = fixture.capture(source, bytes, 20);
        current.wire_version = ManifestVersion::V2;
        current.fetched = DcInstant::from_secs(EPOCH + 21).unwrap();
        fixture.persist(&current, None);
        doctor(&fixture.invoke(&[]), 0);

        let original_manifest = fixture
            .store
            .join("manifests")
            .join(source)
            .join(format!("{}.jsonl", current.canonical_digest()));
        let original_manifest_bytes = fs::read(&original_manifest).unwrap();
        let registry_path = fixture.registry.join("sources.toml");
        let original_registry = fs::read_to_string(&registry_path).unwrap();
        let edition_path = fixture.registry.join("editions/holding.toml");
        let mut edition =
            decode_fmt_edition_1(&fs::read_to_string(&edition_path).unwrap()).unwrap();

        let changed_registry = if substitute_id {
            let replacement = format!("{source}-substituted");
            current.source_id = replacement.clone();
            // Rewrite the public identity coherently while retaining the lineage
            // of the source that actually produced these immutable bytes.
            fixture.persist(&current, None);
            original_registry.replacen(
                &format!("id=\"{source}\""),
                &format!("id=\"{replacement}\""),
                1,
            )
        } else {
            let original_url = fixture.source_urls.get(source).unwrap();
            let replacement = "https://example.invalid/substituted-statute";
            let mut citations = edition.sources.as_slice().to_vec();
            let citation = citations
                .iter_mut()
                .find(|citation| &citation.source_url == original_url)
                .unwrap();
            citation.source_url = replacement.into();
            edition.sources = NonEmpty::new(citations).unwrap();
            fs::write(&edition_path, encode_fmt_edition_1(&edition).unwrap()).unwrap();
            original_registry.replacen(original_url.as_str(), replacement, 1)
        };
        assert_ne!(changed_registry, original_registry);
        fs::write(&registry_path, &changed_registry).unwrap();

        // Neither negative is merely a registry-to-edition URL mismatch. Without
        // the immutable source-identity check both would otherwise look healthy.
        let catalog =
            fdcare_law::source_watch::SourceWatchCatalog::from_sources_toml(&changed_registry)
                .unwrap();
        assert!(catalog.bind(&edition).is_ok());
        let output = fixture.invoke(&[]);
        assert_eq!(output.status.code(), Some(8));
        assert!(String::from_utf8_lossy(&output.stdout).contains("FDCARE-REF-251"));
        assert_eq!(
            fs::read(original_manifest).unwrap(),
            original_manifest_bytes
        );
        let digest = Digest32::blake3(bytes).to_hex();
        assert_eq!(
            fs::read(
                fixture
                    .store
                    .join("cas/blake3")
                    .join(&digest[..2])
                    .join(digest)
            )
            .unwrap(),
            *bytes
        );
    }
}

#[test]
fn historical_v1_manifest_without_source_identity_remains_readable() {
    let fixture = Fixture::new();
    let (source, bytes) = &fixture.sources[0];
    let mut historical = fixture.capture(source, bytes, 20);
    assert_eq!(historical.wire_version, ManifestVersion::V1);
    historical.fetched = DcInstant::from_secs(EPOCH + 21).unwrap();
    historical.rights.lineage = Digest32::blake3(b"historical pre-identity lineage");
    assert_ne!(
        historical.rights.lineage,
        source_identity(source, fixture.source_urls.get(source).unwrap())
    );
    fixture.persist(&historical, None);
    let report = doctor(&fixture.invoke(&[]), 0);
    assert_eq!(report.get("changed_count").unwrap().as_str(), Some("0"));
    assert_eq!(
        report.get("original_unavailable_count").unwrap().as_str(),
        Some("0")
    );
}

#[test]
fn stable_pages_retain_each_source_and_invalid_cursors_refuse() {
    let fixture = Fixture::new();
    let mut sources = BTreeSet::new();
    for cursor in ["0", "1", "2"] {
        let output = fixture.invoke(&["--limit", "1", "--cursor", cursor]);
        let data = doctor(&output, 0);
        let rows = data.get("sources").unwrap().as_array().unwrap();
        assert_eq!(rows.len(), 1);
        sources.insert(
            rows[0]
                .as_object()
                .unwrap()
                .get("source")
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    assert_eq!(sources.len(), 3);
    assert_eq!(fixture.invoke(&["--cursor", "4"]).status.code(), Some(2));
    assert_eq!(fixture.invoke(&["--limit", "0"]).status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn source_store_symlinks_are_refused_without_reading_the_target() {
    let fixture = Fixture::new();
    let link = fixture.root.join("snapshot-link");
    std::os::unix::fs::symlink(&fixture.store, &link).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .env("FDCARE_REGISTRIES_DIR", &fixture.registry)
        .env("FDCARE_LAW_SNAPSHOT_ROOT", &link)
        .env("SOURCE_DATE_EPOCH", (EPOCH + 100).to_string())
        .args(["doctor", "--component", "law_pack", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(8));
    assert!(String::from_utf8_lossy(&output.stdout).contains("FDCARE-REF-251"));
}

#[test]
fn matching_history_and_manifest_whitespace_is_refused() {
    for version in [ManifestVersion::V1, ManifestVersion::V2] {
        let fixture = Fixture::new();
        let mut current = fixture.capture(&fixture.sources[0].0, &fixture.sources[0].1, 20);
        current.wire_version = version;
        current.fetched = DcInstant::from_secs(EPOCH + 21).unwrap();
        fixture.persist(&current, None);
        doctor(&fixture.invoke(&[]), 0);

        let canonical = format!("{}\n", current.to_canonical_json());
        let altered = format!(" {canonical}");
        let manifest_path = fixture
            .store
            .join("manifests")
            .join(&current.source_id)
            .join(format!("{}.jsonl", current.canonical_digest()));
        let history_path = fixture.store.join("snapshot_history.jsonl");
        let history = fs::read_to_string(&history_path).unwrap();
        let altered_history = history.replacen(&canonical, &altered, 1);
        assert_ne!(altered_history, history);
        // Rewriting both copies coherently must not turn noncanonical bytes into
        // valid evidence under the original content-addressed manifest key.
        fs::write(manifest_path, &altered).unwrap();
        fs::write(history_path, altered_history).unwrap();

        let output = fixture.invoke(&[]);
        assert_eq!(output.status.code(), Some(8));
        let envelope = Envelope::decode_and_verify(
            std::str::from_utf8(&output.stdout).unwrap().trim(),
            &VerifyOptions {
                require_certificate: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(envelope.refusal().unwrap().code.as_u16(), 251);
        assert!(envelope.data().get("doctor").is_none());
    }
}

#[test]
fn historical_v1_captured_receipts_require_the_registered_endpoint() {
    let fixture = Fixture::new();
    let (source, bytes) = &fixture.sources[0];
    let expected_url = fixture.source_urls.get(source).unwrap();
    let mut historical = fixture.capture(source, bytes, 20);
    assert_eq!(historical.wire_version, ManifestVersion::V1);
    historical.fetched = DcInstant::from_secs(EPOCH + 21).unwrap();
    historical.rights.lineage = Digest32::blake3(b"historical pre-identity lineage");
    historical.capture_status = CaptureStatus::Captured {
        url: expected_url.clone(),
        http_status: 200,
        byte_len: bytes.len() as u64,
    };
    fixture.persist(&historical, None);
    let manifest_path = fixture
        .store
        .join("manifests")
        .join(source)
        .join(format!("{}.jsonl", historical.canonical_digest()));
    let original_manifest_bytes = fs::read(&manifest_path).unwrap();

    let report = doctor(&fixture.invoke(&[]), 0);
    let observed = report
        .get("sources")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_object().unwrap())
        .find(|row| row.get("source").unwrap().as_str() == Some(source.as_str()))
        .unwrap();
    assert_eq!(
        observed.get("capture_kind").unwrap().as_str(),
        Some("Captured")
    );
    assert_eq!(
        observed.get("original_replayable").unwrap().as_bool(),
        Some(true)
    );

    // Archived V1 lineage predates source identity digests, but its HTTP receipt
    // still must name the exact URL bound to this source and edition.
    let wrong_url = "https://example.invalid/foreign-statute";
    assert_ne!(expected_url.as_str(), wrong_url);
    historical.fetched = DcInstant::from_secs(EPOCH + 22).unwrap();
    historical.capture_status = CaptureStatus::Captured {
        url: wrong_url.into(),
        http_status: 200,
        byte_len: bytes.len() as u64,
    };
    fixture.persist(&historical, None);
    let output = fixture.invoke(&[]);
    assert_eq!(output.status.code(), Some(8));
    let envelope = Envelope::decode_and_verify(
        std::str::from_utf8(&output.stdout).unwrap().trim(),
        &VerifyOptions {
            require_certificate: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(envelope.refusal().unwrap().code.as_u16(), 251);
    assert!(envelope.data().get("doctor").is_none());
    assert_eq!(fs::read(manifest_path).unwrap(), original_manifest_bytes);
}

#[test]
fn default_clock_accepts_an_observation_captured_within_the_current_second() {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    let fixture = Fixture::new();
    let mut manifests: Vec<_> = fixture
        .sources
        .iter()
        .enumerate()
        .map(|(index, (source, bytes))| fixture.capture(source, bytes, 20 + index as i64))
        .collect();
    for attempt in 0..8 {
        // Leave most of a second for the real subprocess. Retry a boundary
        // crossing instead of allowing it to hide a clock that floors seconds.
        let mut captured = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        if !(1..=100_000).contains(&captured.subsec_micros()) {
            std::thread::sleep(Duration::from_micros(
                1_001_000 - u64::from(captured.subsec_micros()),
            ));
            captured = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        }
        if !(1..=100_000).contains(&captured.subsec_micros()) {
            continue;
        }
        let captured_us = i64::try_from(captured.as_micros()).unwrap();
        let captured_day =
            CivilDate::from_unix_days(captured_us.div_euclid(86_400_000_000)).unwrap();
        // This isolated history contains only freshly timestamped synthetic
        // receipts, so the test remains independent of its calendar run date.
        fs::write(fixture.store.join("snapshot_history.jsonl"), b"").unwrap();
        for manifest in &mut manifests {
            manifest.wire_version = ManifestVersion::V2;
            manifest.fetched = DcInstant::from_micros(captured_us);
            manifest.pull_date_utc = captured_day;
            manifest.data_vintage = format!("subsecond-clock-{attempt}");
            fixture.persist(manifest, None);
        }

        let output = Command::new(env!("CARGO_BIN_EXE_fdcare"))
            .env_clear()
            .env("FDCARE_REGISTRIES_DIR", &fixture.registry)
            .env("FDCARE_LAW_SNAPSHOT_ROOT", &fixture.store)
            .args(["doctor", "--component", "law_pack", "--json"])
            .output()
            .unwrap();
        let finished = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let finished_us = i64::try_from(finished.as_micros()).unwrap();
        // The process reports the clock it judged by. A busy host may take longer
        // than a second to finish, so the reading decides, not the time of exit.
        let observed_us = law_clock(&output);
        assert!(
            (captured_us..=finished_us).contains(&observed_us),
            "clock {observed_us} fell outside {captured_us}..={finished_us}",
        );
        if observed_us.div_euclid(1_000_000) != captured_us.div_euclid(1_000_000) {
            continue;
        }
        // The exact same-second interval would be classified as future by a
        // whole-second clock, despite the capture preceding the process start.
        let report = doctor(&output, 0);
        assert_eq!(report.get("source_checks").unwrap().as_str(), Some("3"));
        let expected = captured_us.to_string();
        for source in report.get("sources").unwrap().as_array().unwrap() {
            let source = source.as_object().unwrap();
            assert_eq!(
                source.get("captured_us").unwrap().as_str(),
                Some(expected.as_str())
            );
            assert_eq!(source.get("state").unwrap().as_str(), Some("Unchanged"));
        }
        return;
    }
    panic!("no doctor invocation read its clock within the second of its capture");
}
