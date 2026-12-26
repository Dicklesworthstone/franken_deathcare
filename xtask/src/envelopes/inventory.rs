//! Both envelope gates consume this inventory. Registry entries are evidence,
//! never paths to open or the authority for which commands must be covered.
use super::{ENVELOPE_GOLDENS_RELDIR, FMT_ENV_1_FREEZE_FILES, verb_golden_filename};
use crate::formats::FormatRegistryRow;
use fdcare_claim::envelope::{
    Envelope, EnvelopeError as Error, EnvelopeRefusal, EnvelopeStatus, EnvelopeTraceEvent,
    EnvelopeVersion, FMT_ENV_1_TOP_LEVEL_KEYS, MAX_ENVELOPE_BYTES, VerifyOptions,
    parse_json_bounded,
};
use fdcare_claim::noclaim::NoClaimFlags;
use fdcare_core::ids::Digest32;
use fdcare_core::refusal::{CommandTemplate, RaiseContext, RefusalCatalog};
use fdcare_core::registry::{Milestone, TomlValue, load_verbs, parse_toml};
use fdcare_ledger::ledger::{Anchor, CellId};
use fdcare_ledger::registers::FIVE_REGISTER_CELLS;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

// Reviewed M0 dispatch identities, independent of load_verbs and the golden
// directory. Change only alongside review of an active command transition.
pub(crate) const REVIEWED_ACTIVE_M0: &[&str] = &[
    "ask list",
    "atlas gaps",
    "atlas node show",
    "atlas rules list",
    "atlas search",
    "calendar show",
    "capabilities",
    "cas get",
    "cas verify",
    "case board",
    "case show",
    "cert show",
    "claim absence",
    "claim show",
    "claim trace",
    "claim why",
    "clock explain",
    "completions",
    "crate contract",
    "data gaps",
    "data rights show",
    "data status",
    "data verify-firewall",
    "demand lanes",
    "demand revisions",
    "demand show",
    "demand vintage list",
    "doctor",
    "forecast due",
    "forecast lanes",
    "forecast ledger",
    "forecast register",
    "forecast resolve",
    "forecast score",
    "key show",
    "ledger head",
    "ledger verify",
    "next",
    "ops capacity show",
    "ops snapshot",
    "public reproduce",
    "refclass list",
    "replay",
    "robot-docs",
    "rules coverage",
    "rules evaluate",
    "rules show",
    "scope status",
    "stack show",
    "tape show",
    "tape status",
    "time show",
    "triage",
    "units cards",
    "units dialect show",
    "units map",
    "units show",
    "verify",
    "why",
    "world list",
    "world open",
    "world show",
];

// Known answers remain independent of a regenerated manifest. In particular,
// KAT-DC-09 is a v1 law evaluation, not the N-1 envelope reader.
const EXTRAS: [(&str, &str, &str); 3] = [
    (
        "ledger_anchor.golden.json",
        "ledger anchor",
        "372feb247040ef0935e6700979f083c71219fb03b41b28b31fa90a61d930c2fe",
    ),
    (
        "rules_show_stale.golden.json",
        "rules show",
        "f6825d618a731c7d9e67fa3e61400cb2815a357a05195cee129e26cfd14985af",
    ),
    (
        "rules_evaluate_09.golden.json",
        "rules evaluate",
        "38c8c59987671777473ae09fabaaed6e0162b4ccc6373d9eda057fbde20afd90",
    ),
];

pub(crate) struct Verified {
    pub(super) catalog: RefusalCatalog,
    pub(super) known_verbs: BTreeSet<String>,
    pub(super) active_count: usize,
    pub(super) extras_count: usize,
    pub(super) n_minus_1_verified: bool,
    pub(super) trace: Vec<EnvelopeTraceEvent>,
    pub(super) required_digest: String,
    pub(super) full_digest: String,
    pub(super) registry_inputs: String,
}

pub(super) fn manifest(digests: &BTreeMap<String, String>) -> String {
    let mut buf = String::from("fdcare:fmt-env-1:goldens-manifest:v1\0");
    for (name, hex) in digests {
        buf.push_str(name);
        buf.push(':');
        buf.push_str(hex);
        buf.push('\n');
    }
    Digest32::blake3(buf.as_bytes()).to_hex()
}

fn active_files<'a>(
    names: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeMap<String, &'a str>, Error> {
    let mut files = BTreeMap::new();
    for name in names {
        if name.is_empty()
            || !name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b' ' | b'-'))
        {
            return Err(Error::contract_violation(
                "verbs.toml",
                "unsafe active command name",
            ));
        }
        let file = verb_golden_filename(name);
        if let std::collections::btree_map::Entry::Vacant(entry) = files.entry(file) {
            entry.insert(name);
        } else {
            return Err(Error::contract_violation(
                verb_golden_filename(name),
                "duplicate command or canonical filename collision",
            ));
        }
    }
    for &name in REVIEWED_ACTIVE_M0 {
        let file = verb_golden_filename(name);
        if files.get(&file).copied() != Some(name) {
            return Err(Error::contract_violation(
                file,
                "missing or substituted active M0 verb",
            ));
        }
    }
    for (file, name) in &files {
        if !REVIEWED_ACTIVE_M0.contains(name) {
            return Err(Error::contract_violation(file, "unreviewed active M0 verb"));
        }
    }
    Ok(files)
}

fn pins(
    row: &FormatRegistryRow,
    expected: &BTreeSet<String>,
) -> Result<BTreeMap<String, String>, Error> {
    if row.golden_dir.as_deref() != Some(ENVELOPE_GOLDENS_RELDIR)
        || row.golden_path.is_some()
        || row.fuzz_target != "fuzz:fmt-env-1"
        || row.freeze_status != "frozen"
        || row.status != "active"
        || row.milestone != "M0"
        || row.version != "1.0"
        || row.n_minus_1_version != "0.9"
        || row.codec != "text-json-strict"
    {
        return Err(Error::contract_violation(
            "formats.toml#FMT-ENV-1",
            "invalid frozen row, decoder versions, fuzz target or golden_dir",
        ));
    }
    let mut pins = BTreeMap::new();
    for entry in &row.golden_digests {
        let (name, hex) = entry
            .split_once(':')
            .ok_or_else(|| Error::contract_violation("golden_digests", "expected filename:hex"))?;
        if !expected.contains(name) {
            return Err(Error::contract_violation(
                name,
                "unclassified or unsafe FMT-ENV-1 pin",
            ));
        }
        if hex.len() != 64
            || !hex
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return Err(Error::contract_violation(
                name,
                "pin must be lowercase BLAKE3 hex",
            ));
        }
        if pins.insert(name.to_owned(), hex.to_owned()).is_some() {
            return Err(Error::contract_violation(name, "duplicate FMT-ENV-1 pin"));
        }
    }
    for name in expected {
        if !pins.contains_key(name) {
            return Err(Error::contract_violation(name, "missing FMT-ENV-1 pin"));
        }
    }
    Ok(pins)
}

fn check_directory(root: &Path, expected: &BTreeSet<String>) -> Result<(), Error> {
    let mut dir = root.to_owned();
    for component in Path::new(ENVELOPE_GOLDENS_RELDIR).iter() {
        dir.push(component);
        if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            return Err(Error::contract_violation(
                ENVELOPE_GOLDENS_RELDIR,
                "missing, symlinked or invalid directory component",
            ));
        }
    }
    let fail =
        |e: std::io::Error| Error::contract_violation(ENVELOPE_GOLDENS_RELDIR, e.to_string());
    let mut seen = BTreeSet::new();
    for item in fs::read_dir(&dir).map_err(fail)? {
        let entry = item.map_err(fail)?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::contract_violation(ENVELOPE_GOLDENS_RELDIR, "non-UTF8 filename"))?;
        if !expected.contains(&name) || !entry.file_type().map_err(fail)?.is_file() {
            return Err(Error::contract_violation(
                name,
                "unclassified, symlinked or non-file envelope",
            ));
        }
        seen.insert(name);
    }
    if let Some(name) = expected.difference(&seen).next() {
        return Err(Error::contract_violation(name, "missing envelope golden"));
    }
    Ok(())
}

fn check_fix(env: &Envelope, catalog: &RefusalCatalog) -> Result<(), Error> {
    let Some(r) = env.refusal() else {
        return Ok(());
    };
    let expected = catalog
        .raise(
            r.code,
            RaiseContext::new(&r.what, r.where_.clone(), r.basis.clone()),
        )
        .map_err(|e| Error::contract_violation("refusal", e.to_string()))?;
    // The data and register readers redirect a missing source or digest mismatch to
    // 'why <code>': 'ledger verify' checks a cell, not what they read, and a planned
    // command is no live fix. 'public reproduce' reads the issuer mirror, not a cell.
    let redirected = matches!(r.code.as_u16(), 235 | 250)
        && matches!(
            env.verb().split(' ').next(),
            Some("ask" | "atlas" | "data" | "demand" | "public")
        );
    let mut projected = EnvelopeRefusal::from_core_refusal(&expected);
    if redirected {
        projected.fix_cmd = Some(CommandTemplate {
            program: "fdcare".to_owned(),
            verb: "why".to_owned(),
            argv: vec![r.code.as_u16().to_string()],
        });
    }
    if r != &projected || r.exit != env.exit() || env.status() != EnvelopeStatus::Refused {
        return Err(Error::contract_violation(
            "refusal",
            "refusal status, exit, guidance or recovery differs from catalog and CLI",
        ));
    }
    Ok(())
}

/// Re-sealing the envelope and replacing its pins can hide a stale reference to the
/// preceding journal. Derive the reference from the heads of the reviewed S0 read.
fn check_snapshot_anchor(env: &Envelope) -> Result<(), Error> {
    let snapshot = env
        .data()
        .get("snapshot")
        .and_then(|v| v.as_object())
        .filter(|_| env.status() == EnvelopeStatus::Ok)
        .ok_or_else(|| Error::contract_violation("data.snapshot", "expected the S0 snapshot"))?;
    // Only populated cells appear, once each in ledger order.
    let mut cells = FIVE_REGISTER_CELLS
        .into_iter()
        .chain([CellId::OperationJournal]);
    let mut entries = Vec::new();
    for head in &env.anchor().heads {
        let cell = cells
            .find(|c| c.canonical_id() == head.cell)
            .ok_or_else(|| {
                Error::contract_violation("anchor.heads", "invalid register order or cell")
            })?;
        let digest = Digest32::from_hex(&head.digest)
            .map_err(|e| Error::contract_violation("anchor.heads", e.to_string()))?;
        entries.push((cell, head.seq, digest));
    }
    let anchor = Anchor(entries);
    let (seq, _) = anchor
        .hwm(CellId::OperationJournal)
        .ok_or_else(|| Error::contract_violation("anchor.heads", "missing S0 journal head"))?;
    let field = |key: &str| snapshot.get(key).and_then(|v| v.as_str());
    if field("version_cell") != Some(CellId::OperationJournal.canonical_id())
        || field("version") != Some(seq.to_string().as_str())
    {
        return Err(Error::contract_violation(
            "data.snapshot.version",
            "expected the journal high-water mark",
        ));
    }
    let expected = anchor
        .to_anchor_ref()
        .map_err(|e| Error::contract_violation("anchor.heads", e.to_string()))?;
    if field("anchor_ref") != Some(expected.to_string().as_str()) {
        return Err(Error::digest_mismatch(
            "data.snapshot.anchor_ref",
            "snapshot does not name the envelope heads",
        ));
    }
    Ok(())
}

fn check_wire(
    raw: &str,
    verb: &str,
    name: &str,
    opts: &VerifyOptions<'_>,
    trace: &mut Vec<EnvelopeTraceEvent>,
) -> Result<(), Error> {
    let wire = raw
        .strip_suffix('\n')
        .ok_or_else(|| Error::contract_violation("wire", "expected one terminal LF"))?;
    let decoded = Envelope::decode_and_verify_with_trace(wire, opts, trace)?;
    // Check presence *after* the decoder so forged fields and escaped
    // untrusted bytes still trigger their own specific diagnostics.
    if decoded.certificate().is_none() {
        return Err(Error::contract_violation(
            "certificate",
            "missing certificate",
        ));
    }
    if decoded.verb() != verb {
        return Err(Error::contract_violation("verb", "wrong verb"));
    }
    if name == "fmt_env_1_legacy_v0_9.golden.json" {
        if decoded.source_version() != EnvelopeVersion::V0_9
            || decoded.v() != "1.0"
            || decoded.to_v0_9_wire_json()? != wire
        {
            return Err(Error::contract_violation(
                "v",
                "expected canonical 0.9 wire with 1.0 upgrade",
            ));
        }
    } else {
        let ast = parse_json_bounded(wire, MAX_ENVELOPE_BYTES)?;
        let obj = ast
            .as_object()
            .ok_or_else(|| Error::contract_violation("wire", "expected JSON object"))?;
        if obj.keys().as_slice() != FMT_ENV_1_TOP_LEVEL_KEYS || decoded.to_canonical_json() != wire
        {
            return Err(Error::contract_violation(
                "wire",
                "expected canonical v1 encoding and key order",
            ));
        }
        if obj.get("flags").map(|flags| flags.to_canonical_json())
            != Some(NoClaimFlags::ALL_FALSE.to_canonical_json())
        {
            return Err(Error::flag_violation(
                "flags",
                "expected constant-false flags",
            ));
        }
    }
    if verb == "ops snapshot" {
        check_snapshot_anchor(&decoded)?;
    }
    // Several different freeze vectors are valid envelopes for 'doctor'.
    // A substituted stream or page must not get credit for another scenario.
    let stream = decoded.data().get("stream").and_then(|v| v.as_object());
    let applicable = match name {
        "fmt_env_1_boundary_protected_page.golden.json" => {
            decoded.holds().len() == 32
                && decoded.deadlines().len() == 32
                && decoded.page().is_some_and(|p| p.protected.is_some())
        }
        "fmt_env_1_typical_claims.golden.json" => decoded.claims().len() == 2,
        "fmt_env_1_stream_item.golden.json" => {
            stream.is_some_and(|s| s.get("seq").is_some() && s.get("summary").is_none())
        }
        "fmt_env_1_stream_summary.golden.json" => {
            decoded.exit() == 9
                && stream.is_some_and(|s| s.get("summary").and_then(|v| v.as_object()).is_some())
        }
        "fmt_env_1_refusal_active_fix.golden.json" => {
            decoded.refusal().is_some_and(|r| r.code.as_u16() == 325)
        }
        "fmt_env_1_minimal.golden.json" => {
            decoded.status() == EnvelopeStatus::Ok && decoded.data().entries().is_empty()
        }
        _ => true,
    };
    if !applicable {
        return Err(Error::contract_violation(
            "scenario",
            "wrong freeze scenario",
        ));
    }
    let catalog = opts
        .catalog
        .ok_or_else(|| Error::contract_violation("refusal", "missing refusal catalog"))?;
    check_fix(&decoded, catalog)
}

pub(crate) fn verify_inventory(
    root: &Path,
    row: &FormatRegistryRow,
    canaries: &[String],
) -> Result<Verified, Error> {
    let read = |name: &str| {
        fs::read_to_string(root.join("registries").join(name))
            .map_err(|e| Error::contract_violation(name, e.to_string()))
    };
    let verbs = read("verbs.toml")?;
    let refusals = read("refusals.toml")?;
    let families = read("refusal_families.toml")?;
    let doc =
        parse_toml(&verbs).map_err(|e| Error::contract_violation("verbs.toml", e.to_string()))?;
    let rows = load_verbs(&doc, Milestone::M0)
        .map_err(|e| Error::contract_violation("verbs.toml", e.to_string()))?;
    let active = active_files(rows.iter().map(|r| r.name.as_str()))?;
    let mut known_verbs = BTreeSet::new();
    let mut anchors = 0;
    for item in doc
        .get("verb")
        .and_then(TomlValue::as_array)
        .unwrap_or_default()
    {
        let field = |k: &str| item.as_table()?.get(k)?.as_str();
        if let Some(name) = field("name") {
            known_verbs.insert(name.to_owned());
            if name == "ledger anchor" {
                anchors += 1;
                if field("status") != Some("proposed")
                    || field("milestone") != Some("M0")
                    || field("kind") != Some("admin")
                    || field("id") != Some("verb-ledger-anchor")
                    || field("output_schema") != Some("FMT-ENV-1")
                    || field("action_class") != Some("ac.ledger.admin")
                {
                    return Err(Error::contract_violation(
                        "ledger_anchor.golden.json",
                        "expected a proposed M0 admin verb",
                    ));
                }
            }
        }
        if let Some(aliases) = item
            .as_table()
            .and_then(|t| t.get("aliases"))
            .and_then(TomlValue::as_array)
        {
            known_verbs.extend(
                aliases
                    .iter()
                    .filter_map(TomlValue::as_str)
                    .map(str::to_owned),
            );
        }
    }
    if anchors != 1 {
        return Err(Error::contract_violation(
            "ledger_anchor.golden.json",
            "expected exactly one proposal",
        ));
    }
    let catalog = RefusalCatalog::from_toml(&refusals, &families, &verbs, Milestone::M0)
        .map_err(|e| Error::contract_violation("registries", e.to_string()))?;
    let opts = VerifyOptions {
        catalog: Some(&catalog),
        known_verbs: Some(&known_verbs),
        untrusted_canaries: canaries.to_vec(),
        require_certificate: false,
    };
    let mut expected: BTreeSet<_> = active.keys().cloned().collect();
    for name in FMT_ENV_1_FREEZE_FILES
        .iter()
        .copied()
        .chain(EXTRAS.iter().map(|e| e.0))
    {
        if !expected.insert(name.to_owned()) {
            return Err(Error::contract_violation(
                name,
                "overlapping envelope classes",
            ));
        }
    }
    let recorded = pins(row, &expected)?;
    check_directory(root, &expected)?;
    let mut trace = Vec::new();
    let mut required = BTreeMap::new();
    let mut full = BTreeMap::new();
    for name in expected {
        let extra = EXTRAS.iter().find(|e| e.0 == name);
        let verb = match name.as_str() {
            "fmt_env_1_legacy_v0_9.golden.json" => "why",
            "fmt_env_1_minimal.golden.json" => "capabilities",
            "fmt_env_1_refusal_active_fix.golden.json" => "world open",
            "fmt_env_1_typical_claims.golden.json"
            | "fmt_env_1_boundary_protected_page.golden.json"
            | "fmt_env_1_stream_item.golden.json"
            | "fmt_env_1_stream_summary.golden.json" => "doctor",
            _ => extra
                .map(|e| e.1)
                .or_else(|| active.get(&name).copied())
                .ok_or_else(|| Error::contract_violation(&name, "unclassified vector"))?,
        };
        let path = root.join(ENVELOPE_GOLDENS_RELDIR).join(&name);
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| Error::contract_violation(&name, e.to_string()))?;
        if !meta.is_file() || meta.len() > MAX_ENVELOPE_BYTES as u64 + 1 {
            return Err(Error::contract_violation(
                name,
                "expected bounded regular file",
            ));
        }
        let raw = fs::read_to_string(path)
            .map_err(|e| Error::contract_violation(&name, e.to_string()))?;
        check_wire(&raw, verb, &name, &opts, &mut trace).map_err(|e| {
            Error::new(
                e.code(),
                e.name(),
                e.exit_code(),
                e.fix_hint(),
                format!("{name}:{}", e.field()),
                e.detail(),
            )
        })?;
        let digest = Digest32::blake3(raw.as_bytes()).to_hex();
        if let Some((_, _, answer)) = extra {
            if digest != *answer {
                return Err(Error::contract_violation(
                    name,
                    "wrong reviewed extra scenario",
                ));
            }
        } else {
            required.insert(name.clone(), digest.clone());
        }
        if recorded.get(&name) != Some(&digest) {
            return Err(Error::digest_mismatch(name, "FMT-ENV-1 pin mismatch"));
        }
        full.insert(name, digest);
    }
    let full_digest = manifest(&full);
    if row.golden_manifest_digest.as_deref() != Some(full_digest.as_str()) {
        return Err(Error::digest_mismatch(
            "formats.toml#golden_manifest_digest",
            "full FMT-ENV-1 manifest mismatch",
        ));
    }
    let registry_inputs = [verbs, refusals, families]
        .iter()
        .map(|s| Digest32::blake3(s.as_bytes()).to_hex())
        .collect::<Vec<_>>()
        .join(":");
    Ok(Verified {
        catalog,
        known_verbs,
        active_count: active.len(),
        extras_count: full.len() - required.len(),
        n_minus_1_verified: required.contains_key("fmt_env_1_legacy_v0_9.golden.json"),
        trace,
        required_digest: manifest(&required),
        full_digest,
        registry_inputs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_claim::envelope::{EnvelopeAnchor, EnvelopeBuilder, JsonValue};
    use fdcare_core::kernelctl::DeterminismClass;

    #[test]
    fn snapshot_requires_ordered_heads_and_the_same_journal_cut() -> Result<(), Error> {
        let raw = include_str!(
            "../../../crates/fdcare-cli/tests/goldens/envelopes/ops_snapshot.golden.json"
        );
        let golden = Envelope::decode_and_verify(raw.trim_end(), &VerifyOptions::default())?;
        check_snapshot_anchor(&golden)?;
        let snapshot = golden.data().get("snapshot").expect("S0 snapshot");
        let reject = |anchor: EnvelopeAnchor,
                      data: JsonValue,
                      code: u16,
                      field: &str|
         -> Result<(), Error> {
            let env = EnvelopeBuilder::new("ops snapshot", EnvelopeStatus::Ok, 0)
                .world(golden.world().expect("S0 world").clone())
                .anchor(anchor)
                .data_extension("snapshot", data)
                .seal(DeterminismClass::Exact)
                .build()?;
            let err = check_snapshot_anchor(&env).expect_err("inconsistent snapshot");
            assert_eq!(err.code(), code);
            assert_eq!(err.field(), field);
            Ok(())
        };
        let anchor = golden.anchor();
        reject(anchor.clone(), JsonValue::Null, 526, "data.snapshot")?;
        let mut missing = anchor.clone();
        missing.heads.retain(|h| h.cell != "CELL-OPJ");
        reject(missing, snapshot.clone(), 526, "anchor.heads")?;
        let mut reordered = anchor.clone();
        reordered.heads.reverse();
        reject(reordered, snapshot.clone(), 526, "anchor.heads")?;
        let mut changed = anchor.clone();
        let journal = changed
            .heads
            .iter_mut()
            .find(|h| h.cell == "CELL-OPJ")
            .expect("journal");
        journal.seq += 1;
        reject(changed, snapshot.clone(), 526, "data.snapshot.version")?;
        let mut changed = anchor.clone();
        let case = changed
            .heads
            .iter_mut()
            .find(|h| h.cell == "CELL-CASE")
            .expect("case");
        case.digest = Digest32::blake3(b"different case head").to_hex();
        reject(changed, snapshot.clone(), 235, "data.snapshot.anchor_ref")
    }

    #[test]
    fn active_bijection_rejects_unsafe_duplicate_and_substituted_names() -> Result<(), Error> {
        let names = REVIEWED_ACTIVE_M0.iter().copied();
        let good = active_files(names.clone().rev())?;
        assert_eq!(good.len(), 62);
        for &name in REVIEWED_ACTIVE_M0 {
            assert_eq!(good.get(&verb_golden_filename(name)), Some(&name));
            let missing = names.clone().filter(|&candidate| candidate != name);
            assert!(active_files(missing.clone()).is_err());
            assert!(active_files(missing.chain(["ledger anchor"])).is_err());
            assert!(active_files(names.clone().chain([name])).is_err());
        }
        for unsafe_name in ["../why", "/why", "a\\b", "why\0", "data-gaps", "data gaps "] {
            assert!(active_files(names.clone().chain([unsafe_name])).is_err());
        }
        Ok(())
    }
}
