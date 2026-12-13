//! Real retained SEC bytes plus explicitly synthetic mutations of the same
//! read contract. Synthetic manifests below exist only in tests; none is
//! persisted as a capture, independent witness or public reproduction result.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::wire::{JsonValue, parse_json};
use fdcare_core::rights::source_manifest::{ManifestVersion, SnapshotRefusal};
use fdcare_core::rights::{AccessState, ExportForm, FreshnessState, LicenceObligation, TermsStatus};
use fdcare_core::time::CivilDate;
use fdcare_ingest::edgar::{
    CompanyConceptBatch, MAX_COMPANYCONCEPT_BYTES, MAX_COMPANYCONCEPT_FACTS, MAX_MANIFEST_BYTES,
    read_companyconcept,
};
use fdcare_ingest::snapshot::{CaptureStatus, SourceManifest};

const MANIFEST: &[u8] = include_bytes!(
    "../../../data/snapshots/week1/manifests/7.02/f01df0b660fbad25fa5cc506b1f16107af87c39dda782a702b9a427ae1ef6c89.jsonl"
);
const DATA: &[u8] = include_bytes!(
    "../../../data/snapshots/week1/cas/blake3/fb/fb4d7cb89c071fd83ae234e06e371e3e9fc7ef8c0cbd165f602004e9df64d342"
);
const ROW: &str = r#"{"start":"2024-01-01","end":"2024-12-31","val":100,"accn":"0001628280-25-000001","fy":2025,"fp":"FY","form":"10-K","filed":"2025-02-12"}"#;

fn as_of() -> CivilDate {
    CivilDate::new(2026, 11, 30).unwrap()
}

fn original_manifest() -> SourceManifest {
    SourceManifest::from_json_line(std::str::from_utf8(MANIFEST).unwrap()).unwrap()
}

fn document(rows: &[&str]) -> String {
    format!(
        r#"{{"cik":89089,"taxonomy":"us-gaap","tag":"Revenues","label":"Revenues","description":"Synthetic companyconcept reader fixture.","entityName":"Synthetic issuer fixture","units":{{"USD":[{}]}}}}"#,
        rows.join(",")
    )
}

fn synthetic_manifest(data: &[u8]) -> SourceManifest {
    let mut manifest = original_manifest();
    manifest.data_vintage = "synthetic-reader-test".into();
    manifest.cas_blake3 = Digest32::blake3(data);
    manifest.content_sha256 = Sha256::digest(data);
    if let CaptureStatus::Captured { byte_len, .. } = &mut manifest.capture_status {
        *byte_len = u64::try_from(data.len()).unwrap();
    }
    manifest
}

fn read_with(
    manifest: &SourceManifest,
    data: &[u8],
) -> Result<CompanyConceptBatch, SnapshotRefusal> {
    read_companyconcept(manifest.to_canonical_json().as_bytes(), data, as_of())
}

fn read_synthetic(data: &str) -> Result<CompanyConceptBatch, SnapshotRefusal> {
    read_with(&synthetic_manifest(data.as_bytes()), data.as_bytes())
}

fn corrupt(data: &str) {
    assert_eq!(read_synthetic(data).unwrap_err().code_num, 251);
}

#[test]
fn retained_sci_capture_reads_all_232_exact_facts_with_original_periods_and_pins() {
    let batch = read_companyconcept(MANIFEST, DATA, as_of()).unwrap();
    assert_eq!(batch.cik(), 89089);
    assert_eq!(batch.taxonomy(), "us-gaap");
    assert_eq!(batch.concept(), "Revenues");
    assert_eq!(batch.as_of(), as_of());
    assert_eq!(batch.manifest_digest(), original_manifest().canonical_digest());
    assert_eq!(batch.manifest().cas_blake3, Digest32::blake3(DATA));
    assert_eq!(batch.manifest().content_sha256, Sha256::digest(DATA));
    assert_eq!(batch.facts().len(), 232);
    let nine_months = batch.facts().iter().find(|fact| {
        fact.accession() == "0000089089-26-000098"
            && fact.start() == Some(CivilDate::new(2026, 1, 1).unwrap())
            && fact.end() == CivilDate::new(2026, 9, 30).unwrap()
    }).unwrap();
    assert_eq!(nine_months.value_usd(), 3_307_004_000);
    assert_ne!(nine_months.value_usd(), 3_307_000_000);
    assert_eq!(nine_months.fiscal_year(), 2026);
    assert_eq!(nine_months.fiscal_period(), "Q3");
    assert_eq!(nine_months.form(), "10-Q");
    assert_eq!(nine_months.filed(), CivilDate::new(2026, 10, 29).unwrap());
    assert_eq!(nine_months.frame(), None);
    assert!(nine_months.source_index() < 232);
    assert_ne!(nine_months.cell_digest(), nine_months.extraction_digest());
    assert!(batch.facts().iter().any(|fact| {
        fact.end().year() == 2009 && fact.fiscal_year() == 2011
    }), "a fiscal reporting focus must never rewrite the observation period");
    let annual = batch.facts().iter().find(|fact| {
        fact.accession() == "0001628280-26-007695"
            && fact.end() == CivilDate::new(2025, 12, 31).unwrap()
    }).unwrap();
    assert_eq!(annual.value_usd(), 4_309_234_000);
    assert_eq!(annual.frame(), Some("CY2025"));
}

#[test]
fn repeated_reads_are_byte_identical_and_explicit_about_unverified_evidence() {
    let batch = read_companyconcept(MANIFEST, DATA, as_of()).unwrap();
    let first = batch.to_jsonl();
    assert_eq!(read_companyconcept(MANIFEST, DATA, as_of()).unwrap().to_jsonl(), first);
    assert_eq!(first.lines().count(), 233);
    for line in first.lines() {
        parse_json(line).unwrap();
    }
    let header = parse_json(first.lines().next().unwrap()).unwrap();
    let header = header.as_object().unwrap();
    assert_eq!(header["freshness_state"].as_str(), Some("Unknown"));
    assert_eq!(header["manifest_trust"].as_str(), Some("operator_supplied"));
    assert_eq!(header["independent_witness"], JsonValue::Bool(false));
    assert_eq!(header["terms_bytes_verified"], JsonValue::Bool(false));
    assert_eq!(header["first_publication_verified"], JsonValue::Bool(false));
    assert_eq!(header["reported_decimals"], JsonValue::Null);
    assert_eq!(header["comparable_base_year"], JsonValue::Null);
    assert!(first.contains(r#""value_usd":"3307004000""#));
    assert_eq!(batch.exit_code(), 0);
}

#[test]
fn both_content_hashes_and_recorded_byte_length_are_required() {
    let mut changed = DATA.to_vec();
    changed.push(b' ');
    assert_eq!(read_companyconcept(MANIFEST, &changed, as_of()).unwrap_err().code_num, 251);
    let mut manifest = original_manifest();
    manifest.cas_blake3 = Digest32::blake3(b"wrong BLAKE3");
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 251);
    manifest = original_manifest();
    manifest.content_sha256 = Sha256::digest(b"wrong SHA-256");
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 251);
    manifest = original_manifest();
    if let CaptureStatus::Captured { byte_len, .. } = &mut manifest.capture_status {
        *byte_len += 1;
    }
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 251);
}

#[test]
fn archived_and_current_manifest_versions_retain_their_own_identity() {
    let mut manifest = original_manifest();
    let old = read_with(&manifest, DATA).unwrap();
    manifest.wire_version = ManifestVersion::V2;
    let new = read_with(&manifest, DATA).unwrap();
    assert_eq!(new.facts().len(), old.facts().len());
    assert_ne!(new.manifest_digest(), old.manifest_digest());
    assert_ne!(new.facts()[0].extraction_digest(), old.facts()[0].extraction_digest());
    assert_eq!(new.facts()[0].cell_digest(), old.facts()[0].cell_digest());
    assert_eq!(new.manifest_digest(), manifest.canonical_digest());
}

#[test]
fn exact_issuer_and_endpoint_bindings_do_not_accept_lookalikes_or_other_concepts() {
    let data = document(&[ROW]);
    let mut manifest = synthetic_manifest(data.as_bytes());
    for endpoint in [
        "http://data.sec.gov/api/xbrl/companyconcept/CIK0000089089/us-gaap/Revenues.json",
        "https://data.sec.gov.invalid/api/xbrl/companyconcept/CIK0000089089/us-gaap/Revenues.json",
        "https://data.sec.gov@invalid.example/api/xbrl/companyconcept/CIK0000089089/us-gaap/Revenues.json",
        "https://data.sec.gov/api/xbrl/companyconcept/CIK0001016281/us-gaap/Revenues.json",
        "https://data.sec.gov/api/xbrl/companyconcept/CIK0000089089/dei/Revenues.json",
        "https://data.sec.gov/api/xbrl/companyconcept/CIK0000089089/us-gaap/Assets.json",
        "https://data.sec.gov/api/xbrl/companyconcept/CIK0000089089/us-gaap/Revenues.json?copy=1",
    ] {
        if let CaptureStatus::Captured { url, .. } = &mut manifest.capture_status {
            *url = endpoint.into();
        }
        assert_eq!(read_with(&manifest, data.as_bytes()).unwrap_err().code_num, 251, "{endpoint}");
    }
    corrupt(&data.replacen(r#""cik":89089"#, r#""cik":1016281"#, 1));
    let mut manifest = synthetic_manifest(data.as_bytes());
    manifest.source_id = "7.04".into();
    assert_eq!(read_with(&manifest, data.as_bytes()).unwrap_err().code_num, 250);
}

#[test]
fn carriage_is_admitted_by_its_own_cik_and_source_id() {
    let data = document(&[ROW]).replacen(r#""cik":89089"#, r#""cik":1016281"#, 1);
    let mut manifest = synthetic_manifest(data.as_bytes());
    manifest.source_id = "7.03".into();
    if let CaptureStatus::Captured { url, .. } = &mut manifest.capture_status {
        *url = "https://data.sec.gov/api/xbrl/companyconcept/CIK0001016281/us-gaap/Revenues.json".into();
    }
    let batch = read_with(&manifest, data.as_bytes()).unwrap();
    assert_eq!(batch.cik(), 1_016_281);
    assert_eq!(batch.manifest().source_id, "7.03");
    assert_eq!(batch.facts()[0].value_usd(), 100);
}

#[test]
fn wrong_or_multiple_unit_arrays_are_never_partially_accepted() {
    let data = document(&[ROW]);
    corrupt(&data.replace(r#""USD":"#, r#""USD/shares":"#));
    corrupt(&data.replace(r#""units":{"USD":"#, r#""units":{"CAD":[],"USD":"#));
    corrupt(&data.replace(r#""USD":"#, r#""usd":"#));
    corrupt(&document(&[]));
}

#[test]
fn exact_signed_integers_remain_strings_and_unsupported_numeric_shapes_refuse() {
    for replacement in ["100.5", "\"100\"", "null", "true", "9223372036854775808"] {
        let row = ROW.replace(r#""val":100"#, &format!(r#""val":{replacement}"#));
        corrupt(&document(&[&row]));
    }
    for value in [0_i64, -1, i64::MIN, i64::MAX] {
        let row = ROW.replace(r#""val":100"#, &format!(r#""val":{value}"#));
        let batch = read_synthetic(&document(&[&row])).unwrap();
        assert_eq!(batch.facts()[0].value_usd(), i128::from(value));
        assert!(batch.to_jsonl().contains(&format!(r#""value_usd":"{value}""#)));
    }
}

#[test]
fn optional_instant_start_and_null_frame_are_kept_without_period_inference() {
    let row = ROW.replace(r#""start":"2024-01-01","#, "")
        .replacen("{", r#"{"frame":null,"#, 1);
    let batch = read_synthetic(&document(&[&row])).unwrap();
    let fact = &batch.facts()[0];
    assert_eq!(fact.start(), None);
    assert_eq!(fact.end(), CivilDate::new(2024, 12, 31).unwrap());
    assert_eq!(fact.fiscal_year(), 2025);
    assert_eq!(fact.frame(), None);
    assert!(batch.to_jsonl().contains(r#""start":null"#));
    assert!(batch.to_jsonl().contains(r#""reported_decimals":null"#));
}

#[test]
fn distinct_refilings_preserve_their_values_while_duplicate_contexts_refuse() {
    let later = ROW.replace("25-000001", "26-000002")
        .replace(r#""val":100"#, r#""val":101"#)
        .replace(r#""filed":"2025-02-12""#, r#""filed":"2026-02-12""#)
        .replace(r#""fy":2025"#, r#""fy":2026"#);
    let batch = read_synthetic(&document(&[&later, ROW])).unwrap();
    assert_eq!(batch.facts().len(), 2);
    assert_eq!(batch.facts()[0].value_usd(), 100);
    assert_eq!(batch.facts()[1].value_usd(), 101);
    assert_eq!(batch.facts()[0].source_index(), 1);
    assert_eq!(batch.facts()[1].source_index(), 0);
    assert_eq!(batch.facts()[0].start(), batch.facts()[1].start());
    assert_eq!(batch.facts()[0].end(), batch.facts()[1].end());
    corrupt(&document(&[ROW, ROW]));
    corrupt(&document(&[ROW, &ROW.replace(r#""val":100"#, r#""val":101"#)]));
}

#[test]
fn future_or_inconsistent_capture_and_filing_dates_refuse() {
    let too_early = CivilDate::new(2026, 11, 29).unwrap();
    assert_eq!(read_companyconcept(MANIFEST, DATA, too_early).unwrap_err().code_num, 251);
    assert!(read_companyconcept(MANIFEST, DATA, as_of()).is_ok());
    let mut manifest = original_manifest();
    manifest.pull_date_utc = too_early;
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 251);
    for (from, to) in [
        ("2024-01-01", "2025-01-01"),
        ("2024-12-31", "2025-03-01"),
        ("2024-01-01", "2024-1-01"),
        ("2024-01-01", "2025-02-29"),
        ("2025-02-12", "2026-12-01"),
    ] {
        corrupt(&document(&[&ROW.replace(from, to)]));
    }
}

#[test]
fn malformed_missing_and_unknown_fields_fail_the_whole_document() {
    for fragment in [
        r#""val":100,"#, r#""end":"2024-12-31","#, r#""accn":"0001628280-25-000001","#,
        r#""fy":2025,"#, r#""fp":"FY","#, r#""form":"10-K","#,
    ] {
        corrupt(&document(&[&ROW.replace(fragment, "")]));
    }
    corrupt(&document(&[&ROW.replace(r#","filed":"2025-02-12""#, "")]));
    corrupt(&document(&[&ROW.replacen("{", r#"{"dimensions":{},"#, 1)]));
    corrupt(&document(&[ROW]).replace(r#""label":"Revenues","#, ""));
    corrupt(&document(&[ROW]).replacen("{", r#"{"extra":"unsupported","#, 1));
    corrupt(&document(&[ROW]).replacen("{", r#"{"cik":89089,"#, 1));
    corrupt(&document(&[ROW]).replace("\"val\":100", "\"val\":100,\"val\":100"));
    corrupt(&document(&[ROW]).replace("25-000001", "25-invalid"));
    corrupt(&document(&[ROW]).replace(r#""form":"10-K""#, r#""form":"8-K""#));
    corrupt(&document(&[ROW]).replace(r#""fp":"FY""#, r#""fp":"unknown""#));
    corrupt(&document(&[ROW]).replace(r#""fy":2025"#, r#""fy":0"#));
    let invalid_last = ROW.replace("25-000001", "25-000002")
        .replace(r#""val":100"#, r#""val":null"#);
    corrupt(&document(&[ROW, &invalid_last]));
}

#[test]
fn parser_bounds_reject_oversize_and_deep_inputs_without_partial_facts() {
    let huge = vec![b' '; MAX_COMPANYCONCEPT_BYTES + 1];
    assert_eq!(read_companyconcept(MANIFEST, &huge, as_of()).unwrap_err().code_num, 251);
    let huge_manifest = vec![b' '; MAX_MANIFEST_BYTES + 1];
    assert_eq!(read_companyconcept(&huge_manifest, DATA, as_of()).unwrap_err().code_num, 251);
    assert_eq!(read_companyconcept(b"", DATA, as_of()).unwrap_err().code_num, 251);
    let nested = format!("{}0{}", "[".repeat(33), "]".repeat(33));
    corrupt(&nested);
    let rows = vec![ROW; MAX_COMPANYCONCEPT_FACTS + 1];
    corrupt(&document(&rows));
    let bad_utf8 = [0xff_u8];
    let manifest = synthetic_manifest(&bad_utf8);
    assert_eq!(read_with(&manifest, &bad_utf8).unwrap_err().code_num, 251);
}

#[test]
fn nonpublic_or_unconfirmed_rights_cannot_be_rendered_as_public_facts() {
    let mut manifest = original_manifest();
    manifest.rights.terms = TermsStatus::Unconfirmed;
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 260);
    manifest = original_manifest();
    manifest.rights.export.remove(&ExportForm::Raw);
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 265);
    manifest = original_manifest();
    manifest.rights.obligations.insert(LicenceObligation::NoRedistribution);
    assert!(read_with(&manifest, DATA).is_err());
    manifest = original_manifest();
    manifest.rights.purposes.clear();
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 265);
    manifest = original_manifest();
    manifest.pii_stripped_attestation = None;
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 251);
    manifest = original_manifest();
    manifest.access = AccessState::UnknownAvailability;
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 251);
    manifest = original_manifest();
    manifest.terms_sha256 = Sha256::from_bytes([0; 32]);
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 251);
}

#[test]
fn missing_failed_and_nonhttp_captures_do_not_claim_native_endpoint_evidence() {
    let mut manifest = original_manifest();
    manifest.capture_status = CaptureStatus::Missing {
        reason: "Synthetic missing source".into(), operator_bead: None,
    };
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 250);
    manifest = original_manifest();
    if let CaptureStatus::Captured { http_status, .. } = &mut manifest.capture_status {
        *http_status = 404;
    }
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 251);
    manifest = original_manifest();
    manifest.capture_status = CaptureStatus::Fixture {
        fixture_id: "synthetic-without-authenticated-endpoint".into(), byte_len: DATA.len() as u64,
    };
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 251);
    manifest = original_manifest();
    manifest.wire_version = ManifestVersion::V2;
    manifest.capture_status = CaptureStatus::OperatorProvided { byte_len: DATA.len() as u64 };
    assert_eq!(read_with(&manifest, DATA).unwrap_err().code_num, 251);
}

#[test]
fn retained_stale_state_is_not_reset_by_a_new_read_date() {
    let mut manifest = original_manifest();
    manifest.freshness = FreshnessState::Stale { silent_days: 180 };
    let batch = read_with(&manifest, DATA).unwrap();
    assert_eq!(batch.exit_code(), 4);
    assert!(batch.to_jsonl().contains(r#""freshness_state":"Stale""#));
    assert!(batch.to_jsonl().contains(r#""retained_silent_days":180"#));
    let later = read_companyconcept(
        MANIFEST, DATA, CivilDate::new(2027, 6, 1).unwrap(),
    ).unwrap();
    assert!(later.to_jsonl().contains(r#""freshness_state":"Unknown""#),
        "a raw capture has no authority to declare the live source current");
}

fn retained_paths() -> (PathBuf, PathBuf) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    (
        root.join("data/snapshots/week1/manifests/7.02/f01df0b660fbad25fa5cc506b1f16107af87c39dda782a702b9a427ae1ef6c89.jsonl"),
        root.join("data/snapshots/week1/cas/blake3/fb/fb4d7cb89c071fd83ae234e06e371e3e9fc7ef8c0cbd165f602004e9df64d342"),
    )
}

fn run(manifest: &Path, data: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"))
        .args(["edgar-read", "--manifest"]).arg(manifest)
        .arg("--data").arg(data)
        .args(["--as-of", "2026-11-30"]).output().unwrap()
}

#[test]
fn executable_reads_original_retained_capture_deterministically_without_writes() {
    let (manifest, data) = retained_paths();
    let first = run(&manifest, &data);
    assert_eq!(first.status.code(), Some(0), "{}", String::from_utf8_lossy(&first.stderr));
    assert_eq!(first.stdout, run(&manifest, &data).stdout);
    let text = String::from_utf8(first.stdout).unwrap();
    assert_eq!(text.lines().count(), 233);
    assert!(text.contains(r#""value_usd":"3307004000""#));
    assert_eq!(fs::read(manifest).unwrap(), MANIFEST);
    assert_eq!(fs::read(data).unwrap(), DATA);
}

#[test]
fn executable_refuses_a_bad_last_fact_before_printing_any_prefix() {
    let root = std::env::var_os("BUILD_SSD").map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-scratch"));
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = root.join(format!("edgar-read-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let invalid_last = ROW.replace("25-000001", "25-000002").replace(r#""val":100"#, r#""val":null"#);
    let data = document(&[ROW, &invalid_last]);
    let manifest = synthetic_manifest(data.as_bytes()).to_canonical_json();
    fs::write(dir.join("manifest.jsonl"), &manifest).unwrap();
    fs::write(dir.join("companyconcept.json"), &data).unwrap();
    let output = run(&dir.join("manifest.jsonl"), &dir.join("companyconcept.json"));
    assert_eq!(output.status.code(), Some(8));
    assert!(output.stdout.is_empty(), "no valid prefix may escape a failed batch");
    assert!(String::from_utf8(output.stderr).unwrap().contains("FDCARE-REF-251"));
    assert_eq!(fs::read_to_string(dir.join("manifest.jsonl")).unwrap(), manifest);
    assert_eq!(fs::read_to_string(dir.join("companyconcept.json")).unwrap(), data);
    assert_eq!(fs::read_dir(dir).unwrap().count(), 2);
}

#[test]
fn executable_rejects_duplicate_unknown_and_incomplete_cli_options() {
    for args in [
        vec!["edgar-read", "--manifest", "a", "--manifest", "b", "--as-of", "2026-11-30"],
        vec!["edgar-read", "--manifest", "a", "--data", "b"],
        vec!["edgar-read", "--manifest", "a", "--data", "b", "--unknown", "x"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest")).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
    }
}
