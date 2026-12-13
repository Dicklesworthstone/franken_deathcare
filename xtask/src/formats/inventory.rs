//! Appendix K.2 and §39 work-package obligations. Only the five unfinished M0
//! owners may advance from pending to frozen. Never infer a due date from a label.
use super::{
    APPENDIX_K_FORMAT_IDS, FormatFreezeViolation, FormatRegistryRow, parse_format_registry,
};
use std::collections::BTreeSet;

const BINARY: &str = "binary-le-handwritten";

// ID, first freeze, producer task, wire codec, consuming decoder. In particular
// WP-26 sends a frame to fdcared, WP-27 appends to the ledger, WP-20 delivers
// cards and surfaces to world, and WP-31/37 use separate ingest readers.
type Binding = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);
#[rustfmt::skip]
const REQUIRED: &[Binding] = &[
    ("FMT-ENV-1", "M0", "BD-054", "text-json-strict", "fdcare_cli::envelope"),
    ("FMT-LEDGER-1", "M0", "BD-012,BD-031", BINARY, "fdcare_ledger::ledger"),
    ("FMT-CAS-1", "M0", "BD-031", BINARY, "fdcare_ledger::cas"),
    ("FMT-ANCHOR-1", "M0", "BD-012,BD-031", BINARY, "fdcare_ledger::ledger"),
    ("FMT-WITNESS-1", "M0", "BD-032", BINARY, "fdcare_ledger::witness"),
    ("FMT-CERT-1", "M0", "BD-034", BINARY, "fdcare_ledger::cert"),
    ("FMT-OPJ-1", "M0", "BD-031", BINARY, "fdcare_ledger::ledger"),
    ("FMT-FCST-1", "M0", "BD-033", BINARY, "fdcare_ledger::forecast"),
    ("FMT-TAPE-1", "M0", "BD-033", BINARY, "fdcare_ledger::tape"),
    ("FMT-SCALAR-1", "M0", "BD-220", BINARY, "fdcare_ledger::scalar"),
    ("FMT-SEALER-1", "M0", "BD-010", BINARY, "fdcare_sealer::frame"),
    ("FMT-CLAIM-1", "M0", "BD-027", BINARY, "fdcare_claim::claim"),
    ("FMT-SUPP-CELL-1", "M0", "BD-305", BINARY, "fdcare_core::count"),
    ("FMT-STACK-1", "M0", "BD-021", "text-toml-strict", "xtask::stack"),
    ("FMT-ALLOW-1", "M0", "BD-007", "text-toml-strict", "xtask::scope"),
    ("FMT-LIFT-1", "M0", "BD-007", "text-toml-strict", "xtask::lifts"),
    ("FMT-ASK-1", "M0", "BD-024", "text-toml-strict", "xtask::asks"),
    ("FMT-RESACT-1", "M0", "BD-008", "text-toml-strict", "xtask::reserved_acts"),
    ("FMT-EDITION-1", "M0", "BD-046", "text-toml-strict", "fdcare_law::edition"),
    ("FMT-VINTAGE-1", "M0", "BD-009", "text-jsonl-strict", "fdcare_core::rights::source_manifest"),
    ("FMT-CROSS-1", "M0", "BD-009", "text-jsonl-strict", "fdcare_ingest::crossing"),
    ("FMT-LINEAGE-1", "M0", "BD-223", BINARY, "fdcare_core::rights"),
    ("FMT-TERMS-1", "M0", "BD-223", "text-toml-strict", "fdcare_core::rights::terms"),
    ("FMT-ISSUER-MIRROR-1", "M0", "BD-040", "text-csv-strict", "fdcare_ingest::issuer_mirror"),
    ("FMT-ASSETBASE-CORE-1", "M0", "BD-043", "text-csv-strict", "fdcare_core::rights::assetbase"),
    ("FMT-ASSETBASE-ODBL-1", "M0", "BD-043", "text-jsonl-strict", "fdcare_core::rights::assetbase"),
    ("FMT-ATLAS-2", "M0", "BD-044", BINARY, "fdcare_world::atlas"),
    ("FMT-VERBS-1", "M0", "BD-055", "text-toml-strict", "fdcare_cli::verbs"),
    ("FMT-CLOSURE-1", "M0", "BD-225", "text-toml-strict", "xtask::stack"),
    ("FMT-EVIDBUNDLE-1", "M0", "BD-227", "text-toml-strict", "xtask::evidence"),
    ("FMT-TRUSTBASE-1", "M0", "BD-064", "text-toml-strict", "xtask::trust_base"),
    ("FMT-ATLAS-1", "M1", "WP-09", BINARY, "fdcare_world::atlas"),
    ("FMT-ATLAS-3", "M1", "WP-09", BINARY, "fdcare_world::atlas"),
    ("FMT-ATLAS-4", "M2", "WP-31", BINARY, "fdcare_world::atlas"),
    ("FMT-BOOKPLAN-1", "M2", "WP-27", "text-toml-strict", "fdcare_bridge::fa"),
    ("FMT-CARDPIN-1", "M1", "WP-20", "text-toml-strict", "fdcare_world::cards::physics"),
    ("FMT-COLUMN-1", "M2", "WP-04", BINARY, "fdcare_runtime::storage"),
    ("FMT-CONTRACT-1", "M1", "WP-18", BINARY, "fdcare_world::contract"),
    ("FMT-CUSTODY-1", "M1", "WP-13", BINARY, "fdcare_world::custody"),
    ("FMT-CUSTODY-2", "M1", "WP-13", BINARY, "fdcare_world::custody"),
    ("FMT-CUSTODY-3", "M1", "WP-13", BINARY, "fdcare_world::custody"),
    ("FMT-CUSTODY-4", "M2", "WP-36", BINARY, "fdcare_world::custody"),
    ("FMT-ESTATE-1", "M2", "WP-34", BINARY, "fdcare_world::space::estate"),
    ("FMT-EVIDMAN-1", "M2", "WP-27", "text-json-strict", "fdcare_bridge::fa"),
    ("FMT-FAKEY-1", "M2", "WP-27", "text-string-strict", "fdcare_bridge::fa"),
    ("FMT-FAOUTBOX-1", "M2", "WP-27", BINARY, "fdcare_ledger::fa_outbox"),
    ("FMT-FAVERBS-1", "M2", "WP-27", "text-toml-strict", "xtask::registries"),
    ("FMT-IMPORT-1", "M2", "WP-31", "text-jsonl-strict", "fdcare_ingest::snapshot"),
    ("FMT-MCPCALL-1", "M2", "WP-26", BINARY, "fdcare_cli::mcp"),
    ("FMT-MUTUALAID-1", "M2", "WP-33", BINARY, "fdcare_world::ops"),
    ("FMT-OPS-SWAP-1", "M1", "WP-14", BINARY, "fdcare_world::ops"),
    ("FMT-POSTMAN-1", "M2", "WP-27", BINARY, "fdcare_bridge::fa"),
    ("FMT-PRICELIST-1", "M1", "WP-16", BINARY, "fdcare_world::utter"),
    ("FMT-RECOVERY-1", "M2", "WP-36", BINARY, "fdcare_runtime::recovery"),
    ("FMT-RELEASE-1", "M2", "WP-37", "text-jsonl-strict", "fdcare_ingest::release"),
    ("FMT-RESERVATION-1", "M1", "WP-14", BINARY, "fdcare_world::ops"),
    ("FMT-SCORECARD-1", "M1", "WP-11", BINARY, "fdcare_gym::receipt"),
    ("FMT-SETTLE-1", "M2", "WP-35", BINARY, "fdcare_world::settle"),
    ("FMT-SPACE-1", "M1", "WP-17", BINARY, "fdcare_world::space"),
    ("FMT-SURF-1", "M2", "WP-20", BINARY, "fdcare_world::cards::physics"),
    ("FMT-SVC-1", "M2", "WP-32", BINARY, "fdcare_world::service"),
    ("FMT-TRUST-1", "M1", "WP-18", BINARY, "fdcare_world::trust"),
    ("FMT-UTTER-1", "M1", "WP-16", BINARY, "fdcare_world::utter"),
];

const ADVANCING: [&str; 5] = [
    "FMT-ISSUER-MIRROR-1",
    "FMT-ASSETBASE-CORE-1",
    "FMT-ASSETBASE-ODBL-1",
    "FMT-ATLAS-2",
    "FMT-TRUSTBASE-1",
];

pub(super) fn validate(rows: &[FormatRegistryRow]) -> Result<(), FormatFreezeViolation> {
    let mut seen = BTreeSet::new();
    for row in rows {
        let id = row.id.as_str();
        let fail = |rule, detail: String| FormatFreezeViolation::new(id, rule, 8, detail);
        if !seen.insert(id) {
            return Err(fail(
                "formats.registry.duplicate",
                format!("duplicate format id '{id}'"),
            ));
        }
        let Some(&(_, due, owner, codec, decoder)) = REQUIRED.iter().find(|r| r.0 == id) else {
            return Err(fail(
                "formats.registry.unexpected",
                format!("unexpected Appendix K id '{id}'"),
            ));
        };
        let decoder_crate = decoder
            .split("::")
            .next()
            .unwrap_or_default()
            .replace('_', "-");
        for (actual, expected, rule) in [
            (row.milestone.as_str(), due, "formats.inventory.milestone"),
            (row.owning_bead.as_str(), owner, "formats.inventory.owner"),
            (row.codec.as_str(), codec, "formats.inventory.codec"),
            (
                row.decoder_crate.as_str(),
                decoder_crate.as_str(),
                "formats.inventory.decoder_crate",
            ),
            (
                row.decoder_module.as_str(),
                decoder,
                "formats.inventory.decoder_module",
            ),
        ] {
            if actual != expected {
                return Err(fail(
                    rule,
                    format!("{id} expected '{expected}', found '{actual}'"),
                ));
            }
        }
        let state = row.freeze_status.as_str();
        let permitted = if due == "M0" {
            state == "frozen" || (state == "pending" && ADVANCING.contains(&id))
        } else {
            state == "draft"
        };
        if !permitted {
            return Err(fail(
                "formats.inventory.freeze_status",
                format!("{id} due {due} ({owner}) cannot be '{state}'"),
            ));
        }
        let status = if state == "frozen" {
            "active"
        } else {
            "proposed"
        };
        if row.status != status {
            return Err(fail(
                "formats.registry.h1_status",
                format!(
                    "{id} {state} requires status '{status}', found '{}'",
                    row.status
                ),
            ));
        }
    }
    for &id in APPENDIX_K_FORMAT_IDS {
        if !seen.contains(id) {
            return Err(FormatFreezeViolation::new(
                id,
                "formats.registry.missing_appendix_k",
                8,
                format!("Appendix K format '{id}' missing from registries/formats.toml"),
            ));
        }
    }
    Ok(())
}

/// Counts are a projection of distinct decoder IDs. The real checker supplies
/// only rows that passed their full binary, envelope or text verification.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Coverage {
    pub binary: usize,
    pub text: usize,
    pub pending: Vec<(String, String)>,
}

pub(super) fn coverage(verified: &BTreeSet<&str>) -> Result<Coverage, FormatFreezeViolation> {
    let mut out = Coverage {
        binary: 0,
        text: 0,
        pending: Vec::new(),
    };
    for &(id, due, owner, codec, _) in REQUIRED {
        if due != "M0" {
            continue;
        }
        if !verified.contains(id) {
            out.pending.push((id.to_owned(), owner.to_owned()));
        } else if codec == BINARY {
            out.binary += 1;
        } else {
            out.text += 1;
        }
    }
    if out.binary + out.text != verified.len() {
        let id = verified
            .iter()
            .copied()
            .find(|id| !REQUIRED.iter().any(|r| r.0 == *id && r.1 == "M0"))
            .unwrap_or("FMT-FORMATS-1");
        return Err(FormatFreezeViolation::new(
            id,
            "formats.inventory.unexpected_decoder",
            8,
            format!("{id} is not a due M0 decoder"),
        ));
    }
    Ok(out)
}

impl Coverage {
    pub(crate) fn strict(&self) -> Result<(), FormatFreezeViolation> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let list = self
            .pending
            .iter()
            .map(|(id, owner)| format!("{id}({owner})"))
            .collect::<Vec<_>>()
            .join(", ");
        Err(FormatFreezeViolation::new(
            "FMT-FORMATS-1",
            "formats.pending.strict_m0_exit",
            8,
            format!("M0 exit requires zero pending formats; still pending: {list}"),
        ))
    }
}

/// Expected script counts only. A valid declaration never proves a decoder.
pub(crate) fn declared(raw: &str) -> Result<(String, Coverage), FormatFreezeViolation> {
    let (digest, rows, _) = parse_format_registry(raw)?;
    validate(&rows)?;
    let ids = rows
        .iter()
        .filter(|r| r.freeze_status == "frozen")
        .map(|r| r.id.as_str())
        .collect();
    Ok((digest, coverage(&ids)?))
}

/// Re-pin each isolated registry mutation before entering the normal checker.
/// Replacing the whole row also works after the last owner has frozen it.
pub(crate) fn plant(raw: &str, case: &str) -> Result<String, String> {
    let key = "id = \"FMT-ISSUER-MIRROR-1\"";
    let start = raw.find(key).ok_or("missing issuer row")?;
    let end = raw[start..].find("[[").map_or(raw.len(), |i| start + i);
    let row = &raw[start..end];
    let replace = |field: &str, value: &str| -> Result<String, String> {
        let prefix = format!("{field} = ");
        let line = row
            .lines()
            .find(|l| l.starts_with(&prefix))
            .ok_or_else(|| format!("missing {field}"))?;
        Ok(row.replacen(line, &format!("{prefix}\"{value}\""), 1))
    };
    let change = match case {
        "draft-m0" => replace("freeze_status", "draft")?
            .replace("\nstatus = \"active\"", "\nstatus = \"proposed\""),
        "postpone" => replace("milestone", "M1")?,
        "wrong-owner" => replace("owning_bead", "BD-044")?,
        "missing-decoder" => replace("decoder_module", "")?,
        "swap-id" => replace("id", "FMT-IMPOSTOR-1")?,
        "duplicate-id" => replace("id", "FMT-ENV-1")?,
        "extra-id" => format!("{row}\n[[format]]\n{}", replace("id", "FMT-EXTRA-1")?),
        _ => return Err(format!("unknown inventory case {case}")),
    };
    super::rewrite_registry_canonical_digest(&format!("{}{}{}", &raw[..start], change, &raw[end..]))
}

#[cfg(test)]
mod tests {
    use super::super::FROZEN_M0_BINARY_FORMATS;
    use super::*;
    use fdcare_core::ids::Digest32;

    const ORIGINAL: &str = include_str!("../../tests/fixtures/formats/45a0ae8.toml");
    const LIVE: &str = include_str!("../../../registries/formats.toml");

    #[test]
    fn historical_bd034_exact_totals_and_strict_failure() {
        assert_eq!(
            Digest32::blake3(ORIGINAL.as_bytes()).to_hex(),
            "3d07c5e92330179461ae1ad24f62ceb37375aac21a06c58e2c77733710ea9991"
        );
        let (_, rows, _) = parse_format_registry(ORIGINAL).unwrap();
        assert_eq!(rows.len(), 63);
        let frozen: BTreeSet<_> = rows
            .iter()
            .filter(|r| r.freeze_status == "frozen")
            .map(|r| r.id.as_str())
            .collect();
        let totals = coverage(&frozen).unwrap();
        assert_eq!(totals.binary, 13);
        assert_eq!(totals.text, 13);
        assert_eq!(
            rows.iter().filter(|r| r.freeze_status == "draft").count(),
            32
        );
        let pairs: BTreeSet<_> = rows
            .iter()
            .filter(|r| r.freeze_status == "frozen" && r.codec == BINARY)
            .map(|r| (r.id.as_str(), r.fuzz_target.as_str()))
            .collect();
        assert_eq!(pairs.len(), 13);
        assert!(
            pairs
                .iter()
                .all(|pair| FROZEN_M0_BINARY_FORMATS.contains(pair))
        );
        assert_eq!(
            totals
                .pending
                .iter()
                .map(|r| r.0.as_str())
                .collect::<Vec<_>>(),
            ADVANCING
        );
        assert!(!totals.pending.is_empty());
        let strict_err = totals
            .strict()
            .expect_err("BD-034 has unfinished M0 decoders");
        assert_eq!(strict_err.rule, "formats.pending.strict_m0_exit");
        assert!(strict_err.detail.contains("BD-040"));
        for excluded in ["BD-223", "BD-225", "BD-009"] {
            assert!(!strict_err.detail.contains(excluded));
        }
    }

    #[test]
    fn due_set_is_independent_of_candidate_labels() {
        let (_, rows, _) = parse_format_registry(LIVE).unwrap();
        validate(&rows).unwrap();
        let ids: BTreeSet<_> = REQUIRED.iter().map(|r| r.0).collect();
        assert_eq!(ids.len(), 63);
        assert_eq!(ids, APPENDIX_K_FORMAT_IDS.iter().copied().collect());
        for (i, row) in rows.iter().enumerate() {
            for (field, rule) in [
                ("owner", "formats.inventory.owner"),
                ("milestone", "formats.inventory.milestone"),
                ("codec", "formats.inventory.codec"),
                ("decoder", "formats.inventory.decoder_module"),
                ("crate", "formats.inventory.decoder_crate"),
            ] {
                let mut altered = rows.clone();
                let target = &mut altered[i];
                match field {
                    "owner" => target.owning_bead.clear(),
                    "milestone" => target.milestone = "M4".into(),
                    "codec" => target.codec = "unsupported".into(),
                    "decoder" => target.decoder_module.clear(),
                    _ => target.decoder_crate.clear(),
                }
                let e = validate(&altered).unwrap_err();
                assert_eq!(e.rule, rule);
                assert_eq!(e.format_id, row.id);
            }
            let mut missing = rows.clone();
            missing.remove(i);
            let e = validate(&missing).unwrap_err();
            assert_eq!(e.format_id, row.id);
            assert_eq!(e.rule, "formats.registry.missing_appendix_k");
        }
    }

    #[test]
    fn strict_exit_exact_set_equality() {
        for &(case, id, rule) in super::super::EXIT_DEFECTS {
            let raw = plant(LIVE, case).unwrap();
            let (_, rows, _) = parse_format_registry(&raw)
                .expect("mutation has valid canonical digest and decodes");
            let e = validate(&rows).unwrap_err();
            assert_eq!(e.format_id, id, "{case}");
            assert_eq!(e.rule, rule, "{case}");
        }
        let mut ids: BTreeSet<_> = REQUIRED
            .iter()
            .filter(|r| r.1 == "M0")
            .map(|r| r.0)
            .collect();
        coverage(&ids).unwrap().strict().unwrap();
        ids.remove("FMT-ATLAS-2");
        ids.insert("FMT-ATLAS-3");
        assert_eq!(coverage(&ids).unwrap_err().format_id, "FMT-ATLAS-3");
    }

    #[test]
    fn binary_text_totals_follow_actual_codecs() {
        // Pure set arithmetic. These declarations never enter a golden, a
        // decoder, or a claim about the live repository.
        let (_, rows, _) = parse_format_registry(LIVE).unwrap();
        for mask in 0u32..32 {
            let mut subset = rows.clone();
            let mut expected = Vec::new();
            for (i, id) in ADVANCING.iter().enumerate() {
                let row = subset.iter_mut().find(|r| r.id == *id).unwrap();
                if mask & (1 << i) == 0 {
                    row.freeze_status = "pending".into();
                    row.status = "proposed".into();
                    expected.push((row.id.clone(), row.owning_bead.clone()));
                } else {
                    row.freeze_status = "frozen".into();
                    row.status = "active".into();
                }
            }
            validate(&subset).unwrap();
            let ids: BTreeSet<_> = subset
                .iter()
                .filter(|r| r.freeze_status == "frozen")
                .map(|r| r.id.as_str())
                .collect();
            let totals = coverage(&ids).unwrap();
            let added_binary = usize::from(mask & 8 != 0);
            assert_eq!(totals.binary, 13 + added_binary);
            assert_eq!(totals.text, 13 + mask.count_ones() as usize - added_binary);
            assert_eq!(ids.len(), 26 + mask.count_ones() as usize);
            assert_eq!(totals.pending, expected);
            assert_eq!(totals.strict().is_ok(), mask == 31);
            for id in ADVANCING {
                let mut bad = subset.clone();
                let i = bad.iter().position(|r| r.id == id).unwrap();
                bad[i].freeze_status = "draft".into();
                bad[i].status = "proposed".into();
                let err = validate(&bad).unwrap_err();
                assert_eq!(err.format_id, id);
                assert_eq!(err.rule, "formats.inventory.freeze_status");
                bad[i] = subset[i].clone();
                bad[i].milestone = "M1".into();
                let err = validate(&bad).unwrap_err();
                assert_eq!(err.format_id, id);
                assert_eq!(err.rule, "formats.inventory.milestone");
            }
        }
    }
}
