//! Current-tree part of BD-225. No child process, network, registry writes or
//! promotion of a historical build to a current admission.
use std::{collections::BTreeMap, fs, path::Path};

use fdcare_core::{
    ids::Digest32,
    registry::{TomlValue, canonical_digest, parse_toml},
};

use crate::airlock::{self, AIRLOCKS_REGISTRY, AirlockFailure as Failure, AirlockRow, INGEST_BIN};

use super::{ClosureReceipt, read_ordinary_toml_file, verify_receipt_against_airlock_registry};

type Audit = BTreeMap<String, TomlValue>;

fn mismatch(reason: &str) -> Failure {
    Failure::digest_mismatch("closure", reason)
}

// Apply both the core canonical digest and the airlock reader to the same bytes.
fn registry(root: &Path) -> Result<(AirlockRow, String), Failure> {
    let raw = read_ordinary_toml_file(&root.join(AIRLOCKS_REGISTRY), AIRLOCKS_REGISTRY)
        .map_err(Failure::from_closure_receipt)?;
    let doc = parse_toml(&raw).map_err(|_| mismatch("invalid airlocks registry"))?;
    let digest = canonical_digest(&doc).to_hex();
    let get = |table: &Audit, key: &str, expected: &str| {
        table.get(key).and_then(TomlValue::as_str) == Some(expected)
    };
    let meta = doc
        .get("meta")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| mismatch("missing airlocks metadata"))?;
    if !get(meta, "schema", "fdcare.airlocks/1")
        || !get(meta, "format", "FMT-AIRLOCK-1")
        || !get(meta, "milestone", "M0")
        || !get(meta, "digest", &digest)
    {
        return Err(mismatch("invalid airlocks registry metadata or digest"));
    }
    let rows = airlock::parse_airlock_rows_text(&raw)?;
    airlock::check_bins_have_rows(root, &rows)?;
    let mut matches = rows.into_iter().filter(|row| row.bin == INGEST_BIN);
    let row = matches
        .next()
        .ok_or_else(|| Failure::not_on_allowlist("row", "no active ingest row"))?;
    let active = doc
        .get("airlock")
        .and_then(TomlValue::as_array)
        .into_iter()
        .flatten()
        .filter_map(TomlValue::as_table)
        .filter(|t| get(t, "status", "active") && get(t, "bin", INGEST_BIN))
        .collect::<Vec<_>>();
    if matches.next().is_some()
        || !matches!(active.as_slice(), [entry] if get(entry, "milestone", "M0") && get(entry, "id", &row.id))
        || row.lane != "ingest"
        || row.effect != airlock::EffectClass::Pure
    {
        return Err(Failure::not_on_allowlist(
            "row",
            "expected one active Pure M0 ingest row",
        ));
    }
    Ok((row, digest))
}

fn bind_build(receipt: &ClosureReceipt, row: &AirlockRow, lock: Digest32) -> Result<(), Failure> {
    if receipt.row != row.id
        || receipt.retrieval.archive_blake3 != receipt.source_tree
        || receipt.dependency_closure != lock
        || receipt.command_env != Digest32::blake3(row.build_env.as_bytes())
        || !row.build_hosts.contains(&receipt.rebuilt_on.host)
        || row.build_env.split_whitespace().next() != Some(receipt.rebuilt_on.os_arch.as_str())
    {
        return Err(mismatch(
            "receipt differs from the ingest row, source archive, dependency lock, build host or toolchain",
        ));
    }
    Ok(())
}

fn inputs(
    root: &Path,
    receipt_path: Option<&Path>,
    audit: Option<&Audit>,
) -> Result<String, Failure> {
    let (row, digest) = registry(root)?;
    let closure = airlock::verify_row_digests(root, &row)?;
    let audit_digest = airlock::row_digest(&row);
    let audit_pins_match = audit.is_some_and(|gate| {
        [
            ("row_digest", &digest),
            ("closure_digest", &closure),
            ("binary_digest", &row.binary),
            ("audit_digest", &audit_digest),
        ]
        .iter()
        .all(|(key, pin)| gate.get(*key).and_then(TomlValue::as_str) == Some(pin.as_str()))
    });
    let lock = fs::read(root.join("closures/ingest/Cargo.lock"))
        .map_err(|_| mismatch("missing ingest dependency lock"))?;
    let lock = Digest32::blake3(&lock);
    let receipt = if let Some(path) = receipt_path {
        let raw = read_ordinary_toml_file(path, "closure receipt")
            .map_err(Failure::from_closure_receipt)?;
        let receipt =
            ClosureReceipt::decode_canonical(&raw).map_err(Failure::from_closure_receipt)?;
        verify_receipt_against_airlock_registry(root, &receipt)
            .map_err(Failure::from_closure_receipt)?;
        bind_build(&receipt, &row, lock)?;
        if registry(root)?.1 != digest || airlock::verify_row_digests(root, &row)? != closure {
            return Err(mismatch("inputs changed during receipt verification"));
        }
        format!("\"{}\"", receipt.canonical_digest().to_hex())
    } else {
        "null".to_owned()
    };
    Ok(format!(
        r#"{{"ok":true,"verification_scope":"current-inputs","closure_digest":"{closure}","row_digest":"{digest}","audit_digest":"{audit_digest}","audit_pins_match":{audit_pins_match},"dependency_closure":"{}","closure_receipt_digest":{receipt},"binary_pin_verified":false,"artifact_admission":false,"independent_receipts_verified":false}}"#,
        lock.to_hex()
    ))
}

// The inspector keeps the filed record intact and shows its present applicability separately.
pub(crate) fn inspect(root: &Path, audit: Option<&Audit>) -> String {
    inputs(root, None, audit).unwrap_or_else(|e| e.to_json(None))
}

pub(crate) fn execute(args: &[String], root: &Path) -> (i32, String, String) {
    let path = match args {
        [mode] if mode == "--inputs-only" => None,
        [mode, flag, path]
            if mode == "--inputs-only"
                && flag == "--verify-receipt"
                && !path.is_empty()
                && !path.starts_with('-') =>
        {
            Some(root.join(path))
        }
        _ => {
            return (
                2,
                String::new(),
                "usage: xtask check-airlock --inputs-only [--verify-receipt <FILE>]\n".into(),
            );
        }
    };
    match inputs(root, path.as_deref(), None) {
        Ok(s) => (0, format!("{s}\n"), String::new()),
        Err(e) => (e.exit_code, format!("{}\n", e.to_json(None)), String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::airlock::{ClosureReceiptBuildInput, build_closure_receipt_from_measurement};

    fn root() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
    }

    #[test]
    fn receipt_requires_the_dependency_lock_archive_and_eligible_environment() {
        // A codec control only. Never serialize this as a measurement or file it.
        let (row, _) = registry(root()).unwrap();
        let lock = Digest32::blake3(b"unit-test:lock");
        let receipt = build_closure_receipt_from_measurement(&ClosureReceiptBuildInput {
            row_id: &row.id,
            source_tree_hex: &row.closure,
            dependency_closure: lock,
            command_env_key: &row.build_env,
            primary_binary_hex: &row.binary,
            alt_binary_hex: &row.binary,
            siblings: &row.sibling_trees,
            origin: "unit-test",
            commit: &"a".repeat(40),
            retrieved_by: "unit-test",
            timestamp_utc: "2026-12-01T00:00:00Z",
            remote_fetchable: false,
            host: row.build_hosts.first().unwrap(),
            os_arch: row.build_env.split_whitespace().next().unwrap(),
        })
        .unwrap();
        bind_build(&receipt, &row, lock).unwrap();
        let other = Digest32::blake3(b"unit-test:other");
        for index in 0..6 {
            let mut bad = receipt.clone();
            match index {
                0 => bad.row.push_str("-other"),
                1 => bad.retrieval.archive_blake3 = other,
                2 => bad.dependency_closure = other,
                3 => bad.command_env = other,
                4 => bad.rebuilt_on.host = "unlisted-test-worker".into(),
                _ => bad.rebuilt_on.os_arch = "different-target".into(),
            }
            assert_eq!(
                bind_build(&bad, &row, lock).unwrap_err().code,
                "FDCARE-REF-514"
            );
        }
        let mut divergent = receipt;
        divergent.rebuilt_on.output_blake3 = other;
        let err = ClosureReceipt::decode_canonical(&divergent.to_canonical_toml()).unwrap_err();
        assert_eq!(err.code, "FDCARE-REF-529");
    }

    #[test]
    fn inputs_only_never_selects_a_build_on_ambiguous_flags() {
        for extra in [
            "--measure",
            "--verify-receipt",
            "--planted",
            "--inputs-only",
            "--alt-target",
        ] {
            let args = ["--inputs-only".into(), extra.into()];
            assert_eq!(
                airlock::execute_check_airlock_subcommand(&args, root()).0,
                2
            );
        }
    }
}
