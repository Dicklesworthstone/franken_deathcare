//! The actual ingest executable must bind crossing rights and lineage to the submitted rows.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::Digest32;
use fdcare_core::rights::source_manifest::wire::parse_json;
use fdcare_ingest::producer::closure_digest;
use fdcare_ingest::snapshot::CrossingManifest;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent().unwrap().parent().unwrap().to_path_buf()
}

fn command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
    command.env_clear();
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }
    command
}

fn verify(root: &Path, manifest: &Path) -> Output {
    command()
        .arg("verify")
        .arg("--manifest").arg(manifest)
        .arg("--store").arg(root)
        .arg("--sources").arg(repo_root().join("registries/sources.toml"))
        .arg("--expected-producer").arg(closure_digest().to_hex())
        .output().expect("execute actual ingest verifier")
}

#[test]
fn actual_process_rejects_forged_derived_headers_with_unchanged_rows_and_cas() {
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = repo_root().join("target/test-runs")
        .join(format!("crossing-contract-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let captured = command()
        .arg("snapshot-fixture")
        .arg("--out").arg(&root)
        .arg("--sources").arg(repo_root().join("registries/sources.toml"))
        .output().expect("execute actual ingest capture");
    assert!(captured.status.success(), "{}", String::from_utf8_lossy(&captured.stderr));
    let captured_json = parse_json(std::str::from_utf8(&captured.stdout).unwrap()).unwrap();
    let manifest = captured_json.as_object().unwrap().get("manifest_path")
        .and_then(|value| value.as_str()).unwrap();
    let manifest = PathBuf::from(manifest);
    let raw = fs::read_to_string(&manifest).unwrap();
    let crossing = CrossingManifest::from_jsonl(&raw).unwrap();
    assert_eq!(crossing.contract.producer, closure_digest());

    let accepted = verify(&root, &manifest);
    assert!(accepted.status.success(), "{}", String::from_utf8_lossy(&accepted.stderr));
    for field in ["rights", "lineage"] {
        let mut forged = crossing.clone();
        let digest = Digest32::blake3(format!("forged-{field}").as_bytes());
        match field {
            "rights" => forged.contract.rights = digest,
            "lineage" => forged.contract.lineage = digest,
            _ => unreachable!(),
        }
        let submitted = root.join(format!("forged-{field}.jsonl"));
        fs::write(&submitted, forged.to_canonical_jsonl()).unwrap();
        assert_eq!(forged.manifests, crossing.manifests);
        assert_eq!(forged.contract.manifests, crossing.contract.manifests);
        assert_eq!(forged.contract.producer, crossing.contract.producer);
        let refused = verify(&root, &submitted);
        assert_eq!(refused.status.code(), Some(8), "{field}");
        let response = parse_json(std::str::from_utf8(&refused.stdout).unwrap()).unwrap();
        let response = response.as_object().unwrap();
        assert_eq!(
            response.get("refusal_code").and_then(|value| value.as_str()),
            Some("FDCARE-REF-251"),
            "{field}",
        );
        assert!(
            response.get("detail").and_then(|value| value.as_str()).unwrap().contains(field),
            "{field}",
        );
    }
    assert_eq!(fs::read_to_string(&manifest).unwrap(), raw);
}
