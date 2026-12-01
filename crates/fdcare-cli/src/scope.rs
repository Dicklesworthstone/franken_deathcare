//! Scope and stack read verbs (`BD-060`, plan §29.5, §30.4–§30.8; `GATE-SCOPE-01`).
//!
//! - `fdcare scope status`: the active `registries/allowlist.toml` row (FMT-ALLOW-1): milestone, main-crate
//!   count against its ceiling (≤ 12 through M1), ingest crates, bins, verb ceiling, later rows still proposed.
//! - `fdcare crate contract <crate>`: the nine §30.6 headings of an admitted crate's `CONTRACT.md`, each with
//!   its first line and line count, plus the file digest. A crate outside the active row refuses `524`; a
//!   contract missing a heading refuses `526` naming it.
//! - `fdcare stack show`: the `franken-stack.lock` rows (FMT-STACK-1) with posture, pin and status. Read-only;
//!   a lock that does not parse, or a Lift/Airlock row without a full 40-hex commit pin, refuses `513`.
//!
//! The binary reads the copies of `franken-stack.lock` and of every admitted crate's `CONTRACT.md` that were
//! pinned into it at build time; the allowlist comes from `FDCARE_REGISTRIES_DIR` when set, else the pinned copy.
//! Nothing here writes a file.

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{TomlValue, parse_toml};

/// `franken-stack.lock` as pinned into this binary.
pub const PINNED_STACK_LOCK: &str = include_str!("../../../franken-stack.lock");

/// The nine §30.6 `CONTRACT.md` headings, in order (GATE-CONTRACT-01).
pub const CONTRACT_HEADINGS: [&str; 9] = [
    "Purpose, Layer, Closure and Unlock",
    "Owns and Does Not Own",
    "Public Types and Formats with Versions and Determinism Class",
    "Invariants and Guards",
    "Refusals with Exit and Fix",
    "No-Claims",
    "Stack Rows and Lifts",
    "Verbs and Gates",
    "Split or Retirement Condition",
];

/// Every admitted crate's `CONTRACT.md`, pinned at build time (M0 main closure plus the ingest closure).
pub const PINNED_CONTRACTS: &[(&str, &str)] = &[
    ("xtask", include_str!("../../../xtask/CONTRACT.md")),
    ("fdcare-core", include_str!("../../fdcare-core/CONTRACT.md")),
    ("fdcare-claim", include_str!("../../fdcare-claim/CONTRACT.md")),
    ("fdcare-ledger", include_str!("../../fdcare-ledger/CONTRACT.md")),
    ("fdcare-runtime", include_str!("../../fdcare-runtime/CONTRACT.md")),
    ("fdcare-law", include_str!("../../fdcare-law/CONTRACT.md")),
    ("fdcare-world", include_str!("../../fdcare-world/CONTRACT.md")),
    ("fdcare-gym", include_str!("../../fdcare-gym/CONTRACT.md")),
    ("fdcare-sealer", include_str!("../../fdcare-sealer/CONTRACT.md")),
    ("fdcare-cli", include_str!("../CONTRACT.md")),
    ("fdcare-ingest", include_str!("../../../closures/ingest/CONTRACT.md")),
];

/// Why a scope or stack read refused; each maps to one registry refusal code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScopeError {
    /// `524` NotOnAllowlist: a crate outside the active row, or a row whose main crates exceed its ceiling.
    NotOnAllowlist(String),
    /// `526` ContractIncomplete: an unreadable allowlist, or a contract missing named headings.
    ContractIncomplete(String),
    /// `513` StackLockDrift: the stack lock does not parse or pins a Lift/Airlock row loosely.
    StackLockDrift(String),
}

impl ScopeError {
    /// The registry refusal code.
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::NotOnAllowlist(_) => 524,
            Self::ContractIncomplete(_) => 526,
            Self::StackLockDrift(_) => 513,
        }
    }

    /// The human detail.
    #[must_use]
    pub fn detail(&self) -> &str {
        match self {
            Self::NotOnAllowlist(d) | Self::ContractIncomplete(d) | Self::StackLockDrift(d) => d,
        }
    }
}

/// The active allowlist row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeStatus {
    /// `active_milestone` of the registry.
    pub active_milestone: String,
    /// Row id, e.g. `allow-M0`.
    pub row_id: String,
    /// The row's ceiling on main crates.
    pub max_main_crates: usize,
    /// The row's verb ceiling milestone.
    pub verb_ceiling: String,
    /// Admitted main-closure crates.
    pub main_crates: Vec<String>,
    /// Admitted ingest-closure crates.
    pub ingest_crates: Vec<String>,
    /// Admitted `(crate, bin)` pairs.
    pub bins: Vec<(String, String)>,
    /// Bins that are never shipped.
    pub never_shipped_bins: Vec<(String, String)>,
    /// `milestone:status` of every other row (e.g. `M1:proposed`).
    pub other_rows: Vec<String>,
    /// BLAKE3 of the allowlist bytes read.
    pub digest: String,
}

impl ScopeStatus {
    /// True when `name` is an admitted main or ingest crate.
    #[must_use]
    pub fn admits_crate(&self, name: &str) -> bool {
        self.main_crates.iter().chain(&self.ingest_crates).any(|c| c == name)
    }
}

fn strings(v: Option<&TomlValue>) -> Vec<String> {
    v.and_then(TomlValue::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect())
        .unwrap_or_default()
}

fn pairs(v: Option<&TomlValue>) -> Vec<(String, String)> {
    v.and_then(TomlValue::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|p| match p.as_array() {
                    Some([c, b]) => Some((c.as_str()?.to_owned(), b.as_str()?.to_owned())),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Read the active row of an allowlist (FMT-ALLOW-1).
pub fn scope_status(allowlist_toml: &str) -> Result<ScopeStatus, ScopeError> {
    let doc = parse_toml(allowlist_toml)
        .map_err(|e| ScopeError::ContractIncomplete(format!("registries/allowlist.toml does not parse: {e}")))?;
    let active = doc
        .get_path(&["meta", "active_milestone"])
        .or_else(|| doc.get("active_milestone"))
        .and_then(TomlValue::as_str)
        .ok_or_else(|| ScopeError::ContractIncomplete("registries/allowlist.toml has no active_milestone".into()))?
        .to_owned();
    let rows = doc.get("milestone").and_then(TomlValue::as_array).unwrap_or_default();
    let mut found = None;
    let mut other_rows = Vec::new();
    for row in rows {
        let ms = row.get("milestone").and_then(TomlValue::as_str).unwrap_or("?");
        let st = row.get("status").and_then(TomlValue::as_str).unwrap_or("?");
        if ms == active && st == "active" {
            found = Some(row);
        } else {
            other_rows.push(format!("{ms}:{st}"));
        }
    }
    let row = found.ok_or_else(|| {
        ScopeError::ContractIncomplete(format!("registries/allowlist.toml has no active [[milestone]] row for {active}"))
    })?;
    let max_main_crates = row
        .get("max_main_crates")
        .and_then(TomlValue::as_usize)
        .ok_or_else(|| ScopeError::ContractIncomplete("active allowlist row has no max_main_crates".into()))?;
    let main_crates = strings(row.get_path(&["crates", "main"]));
    let status = ScopeStatus {
        active_milestone: active,
        row_id: row.get("id").and_then(TomlValue::as_str).unwrap_or("?").to_owned(),
        max_main_crates,
        verb_ceiling: row.get("verb_ceiling").and_then(TomlValue::as_str).unwrap_or("?").to_owned(),
        ingest_crates: strings(row.get_path(&["crates", "ingest"])),
        bins: pairs(row.get("bins")),
        never_shipped_bins: pairs(row.get("never_shipped_bins")),
        main_crates,
        other_rows,
        digest: Digest32::blake3(allowlist_toml.as_bytes()).to_hex(),
    };
    if status.main_crates.len() > status.max_main_crates {
        return Err(ScopeError::NotOnAllowlist(format!(
            "allowlist row {} admits {} main crates, above its ceiling of {}",
            status.row_id,
            status.main_crates.len(),
            status.max_main_crates
        )));
    }
    Ok(status)
}

/// One `CONTRACT.md` section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractSection {
    /// The §30.6 heading.
    pub heading: String,
    /// 1-based line of the heading.
    pub line: usize,
    /// Non-empty lines in the section body.
    pub body_lines: usize,
    /// The section's first non-empty line, verbatim.
    pub first_line: String,
}

/// A crate's contract summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractSummary {
    /// Crate name.
    pub crate_name: String,
    /// BLAKE3 of the pinned `CONTRACT.md`.
    pub digest: String,
    /// The nine sections, in heading order.
    pub sections: Vec<ContractSection>,
}

fn normalize(h: &str) -> String {
    h.chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Summarize `contract_md` against the nine §30.6 headings; a missing or empty heading refuses `526`.
pub fn summarize_contract(crate_name: &str, contract_md: &str) -> Result<ContractSummary, ScopeError> {
    let lines: Vec<&str> = contract_md.lines().collect();
    let heads: Vec<(usize, String)> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| l.strip_prefix("## ").map(|h| (i, normalize(h))))
        .collect();
    let mut sections = Vec::with_capacity(CONTRACT_HEADINGS.len());
    let mut missing = Vec::new();
    for want in CONTRACT_HEADINGS {
        let Some(pos) = heads.iter().position(|(_, h)| *h == normalize(want)) else {
            missing.push(want);
            continue;
        };
        let start = heads[pos].0;
        let end = heads.get(pos + 1).map_or(lines.len(), |(i, _)| *i);
        let body: Vec<&str> = lines[start + 1..end].iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
        if body.is_empty() {
            missing.push(want);
            continue;
        }
        sections.push(ContractSection {
            heading: want.to_owned(),
            line: start + 1,
            body_lines: body.len(),
            first_line: body[0].to_owned(),
        });
    }
    if !missing.is_empty() {
        return Err(ScopeError::ContractIncomplete(format!(
            "{crate_name}/CONTRACT.md lacks or leaves empty: {}",
            missing.join("; ")
        )));
    }
    Ok(ContractSummary {
        crate_name: crate_name.to_owned(),
        digest: Digest32::blake3(contract_md.as_bytes()).to_hex(),
        sections,
    })
}

/// The contract of an admitted crate, from the copies pinned into this binary.
pub fn crate_contract(crate_name: &str, scope: &ScopeStatus) -> Result<ContractSummary, ScopeError> {
    if !scope.admits_crate(crate_name) {
        return Err(ScopeError::NotOnAllowlist(format!(
            "crate '{crate_name}' is not on allowlist row {} (main: {}; ingest: {})",
            scope.row_id,
            scope.main_crates.join(", "),
            scope.ingest_crates.join(", ")
        )));
    }
    let md = PINNED_CONTRACTS
        .iter()
        .find(|(name, _)| *name == crate_name)
        .map(|(_, md)| *md)
        .ok_or_else(|| {
            ScopeError::ContractIncomplete(format!("admitted crate '{crate_name}' has no CONTRACT.md pinned in this binary"))
        })?;
    summarize_contract(crate_name, md)
}

/// One `franken-stack.lock` row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackRow {
    /// Row id, e.g. `FD-AS-00`.
    pub id: String,
    /// `Toolchain`, `Consume`, `Lift` or `Airlock`.
    pub posture: String,
    /// Exact pin (version, toolchain or 40-hex commit).
    pub pin: String,
    /// `candidate` or `admitted`.
    pub status: String,
    /// Where the row is confined.
    pub confined_to: String,
    /// Milestone admitted.
    pub admitted: String,
}

/// The lock's rows and its digest; refuses `513` on a lock that does not parse or pins a Lift/Airlock loosely.
pub fn stack_show(lock: &str) -> Result<(Vec<StackRow>, String), ScopeError> {
    let doc = parse_toml(lock).map_err(|e| ScopeError::StackLockDrift(format!("franken-stack.lock does not parse: {e}")))?;
    let rows = doc
        .get("row")
        .and_then(TomlValue::as_array)
        .filter(|r| !r.is_empty())
        .ok_or_else(|| ScopeError::StackLockDrift("franken-stack.lock has no [[row]] entries".into()))?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let field = |k: &str| row.get(k).and_then(TomlValue::as_str).unwrap_or("").to_owned();
        let r = StackRow {
            id: field("id"),
            posture: field("posture"),
            pin: field("pin"),
            status: field("status"),
            confined_to: field("confined_to"),
            admitted: field("admitted"),
        };
        if r.id.is_empty() || r.posture.is_empty() || r.pin.is_empty() {
            return Err(ScopeError::StackLockDrift(format!("row '{}' lacks id, posture or pin", r.id)));
        }
        // P-9 as `xtask stack drift` applies it: a Lift row, or any non-Toolchain/Consume pin that is a git
        // commit id (7+ hex chars), must be a full 40-hex commit.
        let hexish = r.pin.len() >= 7 && r.pin.chars().all(|c| c.is_ascii_hexdigit());
        let full_commit = r.pin.len() == 40 && hexish;
        let needs_commit =
            r.posture == "Lift" || (!matches!(r.posture.as_str(), "Toolchain" | "Consume") && hexish);
        if needs_commit && !full_commit {
            return Err(ScopeError::StackLockDrift(format!(
                "{} row '{}' pins '{}', not a full 40-hex commit (P-9)",
                r.posture, r.id, r.pin
            )));
        }
        out.push(r);
    }
    Ok((out, Digest32::blake3(lock.as_bytes()).to_hex()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PINNED_ALLOWLIST: &str = include_str!("../../../registries/allowlist.toml");

    #[test]
    fn active_row_is_m0_within_its_twelve_crate_ceiling() {
        let s = scope_status(PINNED_ALLOWLIST).expect("pinned allowlist");
        assert_eq!(s.active_milestone, "M0");
        assert_eq!(s.row_id, "allow-M0");
        assert_eq!(s.max_main_crates, 12);
        assert!(s.main_crates.len() <= s.max_main_crates);
        assert!(s.main_crates.iter().any(|c| c == "fdcare-cli"));
        assert_eq!(s.ingest_crates, vec!["fdcare-ingest".to_owned()]);
        assert!(s.bins.contains(&("fdcare-cli".to_owned(), "fdcare".to_owned())));
        assert!(s.other_rows.iter().all(|r| !r.ends_with(":active")));
        assert_eq!(s.digest.len(), 64);
    }

    #[test]
    fn a_row_above_its_ceiling_refuses_524() {
        let over = PINNED_ALLOWLIST.replacen("max_main_crates = 12", "max_main_crates = 3", 1);
        let err = scope_status(&over).expect_err("over ceiling");
        assert_eq!(err.code(), 524);
        assert!(err.detail().contains("above its ceiling of 3"), "{err:?}");
    }

    #[test]
    fn an_allowlist_without_an_active_row_refuses_526() {
        let none = PINNED_ALLOWLIST.replacen("status = \"active\"", "status = \"proposed\"", 1);
        assert_eq!(scope_status(&none).expect_err("no active row").code(), 526);
        assert_eq!(scope_status("not = [toml").expect_err("unparsable").code(), 526);
    }

    #[test]
    fn every_admitted_crate_has_a_complete_pinned_contract() {
        let s = scope_status(PINNED_ALLOWLIST).expect("pinned allowlist");
        for name in s.main_crates.iter().chain(&s.ingest_crates) {
            let c = crate_contract(name, &s).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(c.sections.len(), 9, "{name}");
            assert!(c.sections.iter().all(|x| x.body_lines > 0 && !x.first_line.is_empty()));
        }
    }

    #[test]
    fn a_crate_outside_the_row_refuses_524_and_a_gutted_contract_refuses_526() {
        let s = scope_status(PINNED_ALLOWLIST).expect("pinned allowlist");
        let err = crate_contract("fdcare-mcp", &s).expect_err("not admitted");
        assert_eq!(err.code(), 524);
        assert!(err.detail().contains("fdcare-mcp"));
        let gutted = PINNED_CONTRACTS[0].1.replacen("## No-Claims", "## Disclaimers", 1);
        let err = summarize_contract("xtask", &gutted).expect_err("missing heading");
        assert_eq!(err.code(), 526);
        assert!(err.detail().contains("No-Claims"), "{err:?}");
    }

    #[test]
    fn stack_show_lists_pinned_rows_and_refuses_loose_lift_pins_513() {
        let (rows, digest) = stack_show(PINNED_STACK_LOCK).expect("pinned lock");
        assert!(rows.iter().any(|r| r.id == "FD-RUST-00" && r.posture == "Toolchain"));
        assert!(rows.iter().any(|r| r.id == "FD-AS-00" && r.pin == "=0.7.0"));
        assert_eq!(digest.len(), 64);
        let lift = rows.iter().find(|r| r.posture == "Lift").expect("a lift row");
        let loose = PINNED_STACK_LOCK.replacen(&format!("pin = \"{}\"", lift.pin), "pin = \"abc1234\"", 1);
        let err = stack_show(&loose).expect_err("short sha");
        assert_eq!(err.code(), 513);
        assert!(err.detail().contains("40-hex"), "{err:?}");
        assert_eq!(stack_show("x = 1").expect_err("no rows").code(), 513);
    }
}
