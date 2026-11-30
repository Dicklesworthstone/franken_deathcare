//! L2 reserved-act law projection, `GATE-RESERVED-01` M0 registry auditing, dual-signoff
//! registry-diff governance (§24 law lead + §27 owner), and per-row compile-fail guards
//! (plan §24.1, §24.3, §24.4, §27.19, App. H.4, App. J; `BD-048`).
//!
//! # Invariants
//!
//! - Loads exclusively from real `registries/reserved_acts.toml` + `registries/interlocks.toml`
//!   documents (never a hand-kept table in code).
//! - Every row must declare a valid `basis.kind` (`526` otherwise) and a non-empty `persona`
//!   class (`636` otherwise).
//! - **C128 PARTIAL:** No row with `legal_status = "Uncl"` (`LegalStatus::Uncl`) may carry
//!   `basis.kind = "LegalCited"` (`526`).
//! - **ADJ-2 / `GATE-RESERVED-01`:** A deleted or absent reserved-act row resolves
//!   `Indeterminate` and **remains reserved** (never unreserved or allowed).
//! - **Dual-signoff diff governance (`GATE-RESERVED-01`):** Any diff to
//!   `registries/reserved_acts.toml` requires distinct-human signatures from BOTH the §24 law lead
//!   (`SignoffRole::LawLead`) and the §27 owner (`SignoffRole::ReservedActOwner`), plus full M0
//!   validation of the resulting registry ("a signature never erases a gap", `317` / `318`).
//!
//! # Compile-fail guard on [`ApprovedRegistryDiff`]
//!
//! ```compile_fail,E0451
//! use fdcare_core::acts::HumanId;
//! use fdcare_core::ids::Digest32;
//! use fdcare_core::time::DcInstant;
//! use fdcare_law::reserved::{ApprovedRegistryDiff, RegistryDiffSignature, ReservedRegistryDiff, SignoffRole};
//!
//! let diff = ReservedRegistryDiff {
//!     before_digest: Digest32::blake3(b"before"),
//!     after_digest: Digest32::blake3(b"after"),
//!     added_keys: Vec::new(),
//!     removed_keys: Vec::new(),
//!     modified_keys: Vec::new(),
//!     diff_digest: Digest32::blake3(b"diff"),
//! };
//! let sig = RegistryDiffSignature {
//!     signer: HumanId::mint(1),
//!     role: SignoffRole::LawLead,
//!     diff_digest: diff.diff_digest,
//!     signed_at: DcInstant::from_micros(0),
//! };
//! let _forged = ApprovedRegistryDiff {
//!     diff,
//!     law_lead: sig.clone(),
//!     owner: sig,
//! };
//! ```

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use fdcare_core::acts::{
    APPENDIX_J_ACT_SPECS, ActResolution, ActsRefusal, HumanId, LegalStatus, RefusalBasis,
    ReservedActKey, ReservedActKind, ReservedActRegistry, ReservedActRow,
};
use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::registry::{TomlValue, canonical_digest, parse_toml};
use fdcare_core::time::DcInstant;

use crate::edition::{CoverageGap, Jurisdiction, LawRefusal, LawTraceEvent, LawTraceSink};

const REGISTRY_DIFF_DOMAIN: &[u8] = b"FDCARE-RESERVED-DIFF-V1\0";

// ============================================================================
// Per-Row Law-Layer Compile-Fail Guards (All 41 Appendix J Reserved Acts)
// ============================================================================

/// Sealed zero-sized law-layer slot proving that reserved act `K` cannot be constructed from any
/// agent effect (`INV-P8`, `GATE-RESERVED-01`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LawReservedSlot<K: ReservedActKind>(std::marker::PhantomData<K>);

impl<K: ReservedActKind> LawReservedSlot<K> {
    /// Canonical Appendix J act identifier bound to this slot.
    #[must_use]
    pub const fn act_id() -> &'static str {
        K::ACT_ID
    }

    /// Appendix J row number (`1..=41`).
    #[must_use]
    pub const fn row_number() -> u8 {
        K::ROW_NUMBER
    }
}

macro_rules! define_law_reserved_slot_guard {
    ($alias:ident, $marker:ident, $row:literal) => {
        #[doc = concat!(
            "Law-layer `GATE-RESERVED-01` compile-fail guard for Appendix J.2 row ",
            stringify!($row),
            " (`",
            stringify!($marker),
            "`).\n\n",
            "Proves no agent-reachable constructor exists from `AgentEffect` (`INV-P8`):\n\n",
            "```compile_fail,E0277\n",
            "use fdcare_core::acts::{AgentEffect, HumanAct, ", stringify!($marker), "};\n",
            "fn agent_cannot_construct(e: AgentEffect) -> HumanAct<", stringify!($marker), "> {\n",
            "    <HumanAct<", stringify!($marker), "> as From<AgentEffect>>::from(e)\n",
            "}\n",
            "```\n\n",
            "Proves direct tuple-struct construction of the slot is impossible:\n\n",
            "```compile_fail,E0423\n",
            "use std::marker::PhantomData;\n",
            "use fdcare_core::acts::", stringify!($marker), ";\n",
            "use fdcare_law::reserved::LawReservedSlot;\n",
            "let _forged: LawReservedSlot<", stringify!($marker), "> = LawReservedSlot(PhantomData);\n",
            "```\n"
        )]
        pub type $alias = LawReservedSlot<fdcare_core::acts::$marker>;
    };
}

define_law_reserved_slot_guard!(LawSlotCaseAccepted, CaseAccepted, 1);
define_law_reserved_slot_guard!(LawSlotIdentityVerified, IdentityVerified, 2);
define_law_reserved_slot_guard!(LawSlotCustodyTransfer, CustodyTransfer, 3);
define_law_reserved_slot_guard!(LawSlotAuthorizationVerified, AuthorizationVerified, 4);
define_law_reserved_slot_guard!(LawSlotEmbalmingAuthorization, EmbalmingAuthorization, 5);
define_law_reserved_slot_guard!(LawSlotDispositionReleased, DispositionReleased, 6);
define_law_reserved_slot_guard!(LawSlotCremainsReleased, CremainsReleased, 7);
define_law_reserved_slot_guard!(LawSlotDisinterment, Disinterment, 8);
define_law_reserved_slot_guard!(LawSlotEdrsFiled, EdrsFiled, 9);
define_law_reserved_slot_guard!(LawSlotPublishPriceList, PublishPriceList, 10);
define_law_reserved_slot_guard!(LawSlotPublishConsumerDoc, PublishConsumerDoc, 11);
define_law_reserved_slot_guard!(LawSlotConsentCapture, ConsentCapture, 12);
define_law_reserved_slot_guard!(LawSlotAtNeedRightSale, AtNeedRightSale, 13);
define_law_reserved_slot_guard!(LawSlotTransferRight, TransferRight, 14);
define_law_reserved_slot_guard!(LawSlotDesignateSaleable, DesignateSaleable, 15);
define_law_reserved_slot_guard!(LawSlotReclaim, Reclaim, 16);
define_law_reserved_slot_guard!(
    LawSlotPreneedContractExecution,
    PreneedContractExecution,
    17
);
define_law_reserved_slot_guard!(LawSlotRefundApproved, RefundApproved, 18);
define_law_reserved_slot_guard!(LawSlotTrustWithdrawal, TrustWithdrawal, 19);
define_law_reserved_slot_guard!(LawSlotTrustDistribution, TrustDistribution, 20);
define_law_reserved_slot_guard!(LawSlotTrustPolicyAdopted, TrustPolicyAdopted, 21);
define_law_reserved_slot_guard!(LawSlotPostingApproved, PostingApproved, 22);
define_law_reserved_slot_guard!(LawSlotPolicyAdopted, PolicyAdopted, 23);
define_law_reserved_slot_guard!(LawSlotRegulatorResponse, RegulatorResponse, 24);
define_law_reserved_slot_guard!(LawSlotOverride, Override, 25);
define_law_reserved_slot_guard!(LawSlotCapitalApproved, CapitalApproved, 26);
define_law_reserved_slot_guard!(LawSlotObjectionResolved, ObjectionResolved, 27);
define_law_reserved_slot_guard!(LawSlotDiscrepancyClosed, DiscrepancyClosed, 28);
define_law_reserved_slot_guard!(LawSlotEmbalmingPerformed, EmbalmingPerformed, 29);
define_law_reserved_slot_guard!(LawSlotRemainsDivision, RemainsDivision, 30);
define_law_reserved_slot_guard!(LawSlotRemainsReunited, RemainsReunited, 31);
define_law_reserved_slot_guard!(LawSlotContainerAssigned, ContainerAssigned, 32);
define_law_reserved_slot_guard!(LawSlotProcessOutputRecorded, ProcessOutputRecorded, 33);
define_law_reserved_slot_guard!(LawSlotDeviceRemoved, DeviceRemoved, 34);
define_law_reserved_slot_guard!(LawSlotHazardClearance, HazardClearance, 35);
define_law_reserved_slot_guard!(LawSlotMaturityMatchAttested, MaturityMatchAttested, 36);
define_law_reserved_slot_guard!(LawSlotBenefitClaimSubmitted, BenefitClaimSubmitted, 37);
define_law_reserved_slot_guard!(LawSlotAssistanceAwarded, AssistanceAwarded, 38);
define_law_reserved_slot_guard!(LawSlotSubstituteRight, SubstituteRight, 39);
define_law_reserved_slot_guard!(LawSlotResolutionVerified, ResolutionVerified, 40);
define_law_reserved_slot_guard!(LawSlotRestoreReconciled, RestoreReconciled, 41);

// ============================================================================
// Law-Layer Reserved-Act Registry Wrapper & Auditors
// ============================================================================

/// Outcome of resolving `(act_id, jurisdiction, stage)` against the L2 reserved-act registry.
///
/// Per `ADJ-2` and `GATE-RESERVED-01`, both variants remain **reserved**: a missing or deleted
/// row resolves `IndeterminateReserved`, never unreserved or allowed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReservedLawLookup {
    /// Exact or `Any` scope row found in `registries/reserved_acts.toml`.
    Reserved {
        row_key: ReservedActKey,
        act_id: String,
        jurisdiction: String,
        basis: RefusalBasis,
        persona: String,
        legal_status: LegalStatus,
        world_ceiling: WorldKind,
    },
    /// Row missing or deleted from the registry -> `Indeterminate` AND remains reserved (`ADJ-2`).
    IndeterminateReserved {
        act_id: String,
        jurisdiction: String,
        reason: CoverageGap,
        fix: String,
    },
}

impl ReservedLawLookup {
    /// Both variants are reserved (`ADJ-2`: missing/deleted row => `Indeterminate` => reserved).
    #[must_use]
    pub const fn is_reserved(&self) -> bool {
        true
    }

    /// True when the lookup resolved `Indeterminate` because no row matched.
    #[must_use]
    pub const fn is_indeterminate(&self) -> bool {
        matches!(self, Self::IndeterminateReserved { .. })
    }
}

/// Summary receipt produced by [`ReservedLawRegistry::validate_m0_gate`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReservedGateAudit {
    pub appendix_j_acts_covered: usize,
    pub total_rows: usize,
    pub rows_with_valid_basis: usize,
    pub rows_with_valid_persona: usize,
    pub uncl_legal_cited_violations: usize,
    pub registry_digest: Digest32,
}

/// Law-layer wrapper around [`ReservedActRegistry`] loaded strictly from real registry TOML files.
#[derive(Clone, Debug)]
pub struct ReservedLawRegistry {
    inner: ReservedActRegistry,
    digest: Digest32,
}

impl ReservedLawRegistry {
    /// Load and validate from real `registries/reserved_acts.toml` and `registries/interlocks.toml`.
    pub fn from_toml(reserved_acts_toml: &str, interlocks_toml: &str) -> Result<Self, LawRefusal> {
        let doc = parse_toml(reserved_acts_toml).map_err(|e| LawRefusal::ContractIncomplete {
            rule: "reserved.toml.parse",
            detail: format!("failed to parse reserved_acts.toml: {e}"),
        })?;
        let digest = canonical_digest(&doc);
        let inner = ReservedActRegistry::from_toml(reserved_acts_toml, interlocks_toml)
            .map_err(map_acts_refusal)?;
        Ok(Self { inner, digest })
    }

    /// Underlying S0 [`ReservedActRegistry`].
    #[must_use]
    pub fn inner(&self) -> &ReservedActRegistry {
        &self.inner
    }

    /// All loaded [`ReservedActRow`] entries.
    #[must_use]
    pub fn rows(&self) -> &[ReservedActRow] {
        self.inner.rows()
    }

    /// Canonical BLAKE3 digest of the parsed `reserved_acts.toml` document.
    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.digest
    }

    /// Return a cloned registry with every row for `act_id` removed (for planted missing-row tests).
    #[must_use]
    pub fn without_act(&self, act_id: &str) -> Self {
        let inner = self.inner.without_act(act_id);
        let mut h = Blake3::new();
        h.update(b"FDCARE-RESERVED-WITHOUT-ACT-V1\0");
        h.update(self.digest.as_bytes());
        h.update(act_id.as_bytes());
        Self {
            inner,
            digest: Digest32::from_bytes(h.finalize().0),
        }
    }

    /// Resolve `(act_id, jurisdiction, stage)` for L2/L3 law lookups.
    ///
    /// Never returns unreserved/allowed: a missing or deleted row resolves to
    /// [`ReservedLawLookup::IndeterminateReserved`] with [`CoverageGap::RowMissing`].
    pub fn resolve_for_law(
        &self,
        act_id: &str,
        jurisdiction: &Jurisdiction,
        stage: Option<&str>,
        trace: &mut dyn LawTraceSink,
    ) -> ReservedLawLookup {
        match self.inner.resolve(act_id, jurisdiction.as_str(), stage) {
            ActResolution::Reserved(row) => {
                let row_key = row.key();
                trace.record(LawTraceEvent {
                    event: "reserved_act_lookup",
                    world: "law-pure".to_owned(),
                    edition_id: row.id.as_str().to_owned(),
                    jurisdiction: jurisdiction.as_str().to_owned(),
                    topic: "reserved-acts".to_owned(),
                    verification: format!(
                        "basis={},persona={}",
                        basis_kind_label(&row.basis),
                        row.persona.as_str()
                    ),
                    digest: self.digest,
                    outcome: "Reserved".to_owned(),
                    refusal_code: None,
                    exit_code: None,
                    fix: None,
                });
                ReservedLawLookup::Reserved {
                    row_key,
                    act_id: row.id.as_str().to_owned(),
                    jurisdiction: row.jurisdiction.as_str().to_owned(),
                    basis: row.basis.clone(),
                    persona: row.persona.as_str().to_owned(),
                    legal_status: row.legal_status,
                    world_ceiling: row.world_ceiling,
                }
            }
            ActResolution::Indeterminate {
                act_id: missing_act,
                jurisdiction: missing_jur,
                reason,
                ..
            } => {
                let gap = CoverageGap::RowMissing {
                    jurisdiction: missing_jur.clone(),
                    topic: "reserved-acts".to_owned(),
                    aspect: missing_act.clone(),
                };
                let fix = gap.fix_text();
                trace.record(LawTraceEvent {
                    event: "reserved_act_lookup",
                    world: "law-pure".to_owned(),
                    edition_id: missing_act.clone(),
                    jurisdiction: missing_jur.clone(),
                    topic: "reserved-acts".to_owned(),
                    verification: reason.to_owned(),
                    digest: self.digest,
                    outcome: "IndeterminateReserved".to_owned(),
                    refusal_code: None,
                    exit_code: None,
                    fix: Some(fix.clone()),
                });
                ReservedLawLookup::IndeterminateReserved {
                    act_id: missing_act,
                    jurisdiction: missing_jur,
                    reason: gap,
                    fix,
                }
            }
        }
    }

    /// Run the complete `GATE-RESERVED-01` M0 audit over real `reserved_acts.toml` + `interlocks.toml`:
    /// - Every `[[act]]` row declares a valid `basis.kind` (`526` if missing/invalid) and a non-empty
    ///   `persona` class (`636` if missing/empty).
    /// - Zero `UNCL` rows carry `LegalCited` (C128 PARTIAL, `526`).
    /// - All 41 Appendix J.2 acts are covered, keys are unique, world ceiling is `Sim`, and D5
    ///   objection interlock invariants hold.
    pub fn validate_m0_gate(
        reserved_acts_toml: &str,
        interlocks_toml: &str,
        trace: &mut dyn LawTraceSink,
    ) -> Result<ReservedGateAudit, Vec<LawRefusal>> {
        let mut errors = Vec::new();
        let mut rows_checked = 0usize;

        match audit_basis_and_persona_rows(reserved_acts_toml) {
            Ok(n) => rows_checked = n,
            Err(mut errs) => errors.append(&mut errs),
        }
        if let Err(mut errs) = audit_uncl_not_legal_cited(reserved_acts_toml) {
            errors.append(&mut errs);
        }

        let reg = match Self::from_toml(reserved_acts_toml, interlocks_toml) {
            Ok(r) => r,
            Err(e) => {
                if errors.is_empty() {
                    errors.push(e);
                }
                trace.record(LawTraceEvent {
                    event: "reserved_gate_audit",
                    world: "law-pure".to_owned(),
                    edition_id: "reserved_acts.toml".to_owned(),
                    jurisdiction: "Any".to_owned(),
                    topic: "reserved-acts".to_owned(),
                    verification: "ReservedRegistry".to_owned(),
                    digest: Digest32::from_bytes([0u8; 32]),
                    outcome: "Failed".to_owned(),
                    refusal_code: errors.first().map(LawRefusal::code),
                    exit_code: errors.first().map(LawRefusal::exit_code),
                    fix: errors.first().map(|e| e.fix().to_owned()),
                });
                return Err(errors);
            }
        };

        if let Err(acts_errs) = reg.inner.validate_m0() {
            for e in acts_errs {
                errors.push(map_acts_refusal(e));
            }
        }

        if !errors.is_empty() {
            trace.record(LawTraceEvent {
                event: "reserved_gate_audit",
                world: "law-pure".to_owned(),
                edition_id: "reserved_acts.toml".to_owned(),
                jurisdiction: "Any".to_owned(),
                topic: "reserved-acts".to_owned(),
                verification: "ReservedRegistry".to_owned(),
                digest: reg.digest,
                outcome: "Failed".to_owned(),
                refusal_code: errors.first().map(LawRefusal::code),
                exit_code: errors.first().map(LawRefusal::exit_code),
                fix: errors.first().map(|e| e.fix().to_owned()),
            });
            return Err(errors);
        }

        let distinct_acts: BTreeSet<&str> = reg.rows().iter().map(|r| r.id.as_str()).collect();
        let audit = ReservedGateAudit {
            appendix_j_acts_covered: distinct_acts.len(),
            total_rows: reg.rows().len().max(rows_checked),
            rows_with_valid_basis: reg.rows().len(),
            rows_with_valid_persona: reg.rows().len(),
            uncl_legal_cited_violations: 0,
            registry_digest: reg.digest,
        };
        trace.record(LawTraceEvent {
            event: "reserved_gate_audit",
            world: "law-pure".to_owned(),
            edition_id: "reserved_acts.toml".to_owned(),
            jurisdiction: "Any".to_owned(),
            topic: "reserved-acts".to_owned(),
            verification: format!(
                "acts={}/{},rows={}",
                audit.appendix_j_acts_covered,
                APPENDIX_J_ACT_SPECS.len(),
                audit.total_rows
            ),
            digest: reg.digest,
            outcome: "Passed".to_owned(),
            refusal_code: None,
            exit_code: Some(0),
            fix: None,
        });
        Ok(audit)
    }
}

/// Canonical string label for a [`RefusalBasis`] kind.
#[must_use]
pub const fn basis_kind_label(basis: &RefusalBasis) -> &'static str {
    match basis {
        RefusalBasis::LegalCited { .. } => "LegalCited",
        RefusalBasis::LicensedAct { .. } => "LicensedAct",
        RefusalBasis::ExternalAuthority { .. } => "ExternalAuthority",
        RefusalBasis::EthicalPolicy => "EthicalPolicy",
        RefusalBasis::OwnerPreference => "OwnerPreference",
        RefusalBasis::LegalIndeterminate { .. } => "LegalIndeterminate",
        RefusalBasis::ConsentMissing => "ConsentMissing",
    }
}

const VALID_BASIS_KINDS: &[&str] = &[
    "LegalCited",
    "LicensedAct",
    "ExternalAuthority",
    "EthicalPolicy",
    "OwnerPreference",
    "LegalIndeterminate",
    "ConsentMissing",
];

/// Audit every `[[act]]` row in raw `reserved_acts.toml` to verify both a declared `basis.kind`
/// (`526` if missing/invalid) and a non-empty `persona` class (`636` if missing/empty).
pub fn audit_basis_and_persona_rows(reserved_acts_toml: &str) -> Result<usize, Vec<LawRefusal>> {
    let doc = parse_toml(reserved_acts_toml).map_err(|e| {
        vec![LawRefusal::ContractIncomplete {
            rule: "reserved.toml.parse",
            detail: format!("failed to parse reserved_acts.toml: {e}"),
        }]
    })?;
    let Some(acts) = doc.get("act").and_then(TomlValue::as_array) else {
        return Err(vec![LawRefusal::ContractIncomplete {
            rule: "reserved.acts.missing",
            detail: "reserved_acts.toml has no [[act]] array".to_owned(),
        }]);
    };

    let mut errors = Vec::new();
    for (idx, item) in acts.iter().enumerate() {
        let Some(tbl) = item.as_table() else {
            errors.push(LawRefusal::ContractIncomplete {
                rule: "reserved.act.table",
                detail: format!("[[act]][{idx}] is not a table"),
            });
            continue;
        };
        let act_id = tbl
            .get("id")
            .and_then(TomlValue::as_str)
            .unwrap_or("<missing-id>")
            .to_owned();

        // Check `basis.kind` (required on every row).
        let basis_kind = tbl
            .get("basis")
            .and_then(TomlValue::as_table)
            .and_then(|b| b.get("kind"))
            .and_then(TomlValue::as_str)
            .map(str::trim);
        match basis_kind {
            Some(kind) if VALID_BASIS_KINDS.contains(&kind) => {}
            Some(other) => errors.push(LawRefusal::ContractIncomplete {
                rule: "reserved.basis.kind",
                detail: format!(
                    "row [[act]][{idx}] ('{act_id}') declares unknown basis.kind '{other}'"
                ),
            }),
            None => errors.push(LawRefusal::ContractIncomplete {
                rule: "reserved.basis.missing",
                detail: format!("row [[act]][{idx}] ('{act_id}') missing required basis.kind"),
            }),
        }

        // Check `persona` class (required non-empty on every row; 636 otherwise).
        let persona = tbl
            .get("persona")
            .and_then(TomlValue::as_str)
            .map(str::trim);
        match persona {
            Some(p) if !p.is_empty() => {}
            _ => errors.push(LawRefusal::MissingPersonaClass {
                act_id: act_id.clone(),
                detail: format!(
                    "row [[act]][{idx}] ('{act_id}') missing required non-empty persona class (636)"
                ),
            }),
        }
    }

    if errors.is_empty() {
        Ok(acts.len())
    } else {
        Err(errors)
    }
}

/// Enforce `C128 PARTIAL`: zero rows with `legal_status = "Uncl"` (case-insensitive `"UNCL"`)
/// may carry `basis.kind = "LegalCited"`.
pub fn audit_uncl_not_legal_cited(reserved_acts_toml: &str) -> Result<usize, Vec<LawRefusal>> {
    let doc = parse_toml(reserved_acts_toml).map_err(|e| {
        vec![LawRefusal::ContractIncomplete {
            rule: "reserved.toml.parse",
            detail: format!("failed to parse reserved_acts.toml: {e}"),
        }]
    })?;
    let Some(acts) = doc.get("act").and_then(TomlValue::as_array) else {
        return Err(vec![LawRefusal::ContractIncomplete {
            rule: "reserved.acts.missing",
            detail: "reserved_acts.toml has no [[act]] array".to_owned(),
        }]);
    };

    let mut errors = Vec::new();
    for (idx, item) in acts.iter().enumerate() {
        let Some(tbl) = item.as_table() else {
            continue;
        };
        let act_id = tbl
            .get("id")
            .and_then(TomlValue::as_str)
            .unwrap_or("<missing-id>");
        let status_raw = tbl
            .get("legal_status")
            .and_then(TomlValue::as_str)
            .unwrap_or("");
        let is_uncl = status_raw.eq_ignore_ascii_case("uncl");
        let basis_kind = tbl
            .get("basis")
            .and_then(TomlValue::as_table)
            .and_then(|b| b.get("kind"))
            .and_then(TomlValue::as_str)
            .unwrap_or("");
        if is_uncl && basis_kind == "LegalCited" {
            errors.push(LawRefusal::ContractIncomplete {
                rule: "c128.uncl_no_legal_cited",
                detail: format!(
                    "row [[act]][{idx}] ('{act_id}') has legal_status='{status_raw}' (UNCL) with basis.kind='LegalCited' (C128 PARTIAL forbids citing UNCL as legally reserved)"
                ),
            });
        }
    }

    if errors.is_empty() {
        Ok(acts.len())
    } else {
        Err(errors)
    }
}

// ============================================================================
// Dual-Signoff Registry Diff Governance (§24 Law Lead + §27 Owner)
// ============================================================================

/// Required human signoff role for a diff to `registries/reserved_acts.toml` (`GATE-RESERVED-01`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SignoffRole {
    /// §24 law lead (owns legal basis and jurisdiction rows).
    LawLead,
    /// §27 owner (owns reserved-act schema, slots, and authority boundary).
    ReservedActOwner,
}

impl SignoffRole {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LawLead => "section_24_law_lead",
            Self::ReservedActOwner => "section_27_owner",
        }
    }
}

/// One human signature binding a [`SignoffRole`] to an exact [`ReservedRegistryDiff::diff_digest`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegistryDiffSignature {
    pub signer: HumanId,
    pub role: SignoffRole,
    pub diff_digest: Digest32,
    pub signed_at: DcInstant,
}

/// Deterministic structural diff between two versions of `registries/reserved_acts.toml`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReservedRegistryDiff {
    pub before_digest: Digest32,
    pub after_digest: Digest32,
    pub added_keys: Vec<String>,
    pub removed_keys: Vec<String>,
    pub modified_keys: Vec<String>,
    pub diff_digest: Digest32,
}

impl ReservedRegistryDiff {
    /// Compute the canonical structural diff between `before_acts_toml` and `after_acts_toml`.
    pub fn compute(before_acts_toml: &str, after_acts_toml: &str) -> Result<Self, LawRefusal> {
        let before_doc =
            parse_toml(before_acts_toml).map_err(|e| LawRefusal::ContractIncomplete {
                rule: "reserved.diff.before_parse",
                detail: format!("invalid before reserved_acts.toml: {e}"),
            })?;
        let after_doc =
            parse_toml(after_acts_toml).map_err(|e| LawRefusal::ContractIncomplete {
                rule: "reserved.diff.after_parse",
                detail: format!("invalid after reserved_acts.toml: {e}"),
            })?;
        let before_digest = canonical_digest(&before_doc);
        let after_digest = canonical_digest(&after_doc);

        let before_map = index_raw_act_rows(&before_doc);
        let after_map = index_raw_act_rows(&after_doc);

        let mut added_keys = Vec::new();
        let mut removed_keys = Vec::new();
        let mut modified_keys = Vec::new();

        for (k, v) in &after_map {
            match before_map.get(k) {
                None => added_keys.push(k.clone()),
                Some(prev) if prev != v => modified_keys.push(k.clone()),
                Some(_) => {}
            }
        }
        for k in before_map.keys() {
            if !after_map.contains_key(k) {
                removed_keys.push(k.clone());
            }
        }

        let mut h = Blake3::new();
        h.update(REGISTRY_DIFF_DOMAIN);
        h.update(before_digest.as_bytes());
        h.update(after_digest.as_bytes());
        for list in [&added_keys, &removed_keys, &modified_keys] {
            h.update(&(list.len() as u32).to_le_bytes());
            for k in list {
                h.update(&(k.len() as u32).to_le_bytes());
                h.update(k.as_bytes());
            }
        }
        let diff_digest = Digest32::from_bytes(h.finalize().0);

        Ok(Self {
            before_digest,
            after_digest,
            added_keys,
            removed_keys,
            modified_keys,
            diff_digest,
        })
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.before_digest == self.after_digest
            && self.added_keys.is_empty()
            && self.removed_keys.is_empty()
            && self.modified_keys.is_empty()
    }
}

/// Validated dual-signed approval for a `registries/reserved_acts.toml` diff (`GATE-RESERVED-01`).
///
/// Fields are strictly private: can only be constructed by [`approve_registry_diff`], which
/// enforces both distinct-human signatures (§24 law lead + §27 owner) AND full M0 gate validity.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ApprovedRegistryDiff {
    diff: ReservedRegistryDiff,
    law_lead: RegistryDiffSignature,
    owner: RegistryDiffSignature,
}

impl ApprovedRegistryDiff {
    #[must_use]
    pub const fn diff(&self) -> &ReservedRegistryDiff {
        &self.diff
    }

    #[must_use]
    pub const fn law_lead(&self) -> &RegistryDiffSignature {
        &self.law_lead
    }

    #[must_use]
    pub const fn owner(&self) -> &RegistryDiffSignature {
        &self.owner
    }
}

fn ct_eq_digest32(a: &Digest32, b: &Digest32) -> bool {
    let mut diff: u8 = 0;
    for (x, y) in a.as_bytes().iter().zip(b.as_bytes().iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Approve a `registries/reserved_acts.toml` diff only when:
/// 1. Both a §24 `LawLead` and a §27 `ReservedActOwner` signature are present and bound to
///    `diff.diff_digest` (`317` otherwise),
/// 2. The two signers are **distinct humans** (`law_lead.signer != owner.signer`; `318` otherwise),
/// 3. The resulting `after_acts_toml` passes `ReservedLawRegistry::validate_m0_gate` (no signature
///    may admit a `UNCL + LegalCited`, missing-basis, or missing-persona row).
pub fn approve_registry_diff(
    diff: ReservedRegistryDiff,
    after_acts_toml: &str,
    interlocks_toml: &str,
    signatures: &[RegistryDiffSignature],
    trace: &mut dyn LawTraceSink,
) -> Result<ApprovedRegistryDiff, LawRefusal> {
    let mut law_lead: Option<RegistryDiffSignature> = None;
    let mut owner: Option<RegistryDiffSignature> = None;

    for entry in signatures {
        if !ct_eq_digest32(&entry.diff_digest, &diff.diff_digest) {
            let err = LawRefusal::DualSignoffRequired {
                detail: format!(
                    "signature by {} ({}) binds diff_digest {}, expected {}",
                    entry.signer,
                    entry.role.as_str(),
                    entry.diff_digest.to_hex(),
                    diff.diff_digest.to_hex(),
                ),
            };
            trace.record(LawTraceEvent {
                event: "reserved_diff_signoff",
                world: "law-pure".to_owned(),
                edition_id: "reserved_acts.toml".to_owned(),
                jurisdiction: "Any".to_owned(),
                topic: "reserved-acts".to_owned(),
                verification: "DualSignoff".to_owned(),
                digest: diff.diff_digest,
                outcome: "Refused".to_owned(),
                refusal_code: Some(err.code()),
                exit_code: Some(err.exit_code()),
                fix: Some(err.fix().to_owned()),
            });
            return Err(err);
        }
        match entry.role {
            SignoffRole::LawLead => {
                if law_lead.is_none() {
                    law_lead = Some(entry.clone());
                }
            }
            SignoffRole::ReservedActOwner => {
                if owner.is_none() {
                    owner = Some(entry.clone());
                }
            }
        }
    }

    let (Some(lead_entry), Some(owner_entry)) =
        (law_lead.as_ref().cloned(), owner.as_ref().cloned())
    else {
        let missing = match (law_lead.is_some(), owner.is_some()) {
            (false, false) => "both section_24_law_lead and section_27_owner",
            (false, true) => "section_24_law_lead (§24 law lead)",
            (true, false) => "section_27_owner (§27 owner)",
            (true, true) => unreachable!(),
        };
        let err = LawRefusal::DualSignoffRequired {
            detail: format!(
                "reserved_acts.toml diff requires both §24 law lead and §27 owner signatures (missing {missing})"
            ),
        };
        trace.record(LawTraceEvent {
            event: "reserved_diff_signoff",
            world: "law-pure".to_owned(),
            edition_id: "reserved_acts.toml".to_owned(),
            jurisdiction: "Any".to_owned(),
            topic: "reserved-acts".to_owned(),
            verification: "DualSignoff".to_owned(),
            digest: diff.diff_digest,
            outcome: "Refused".to_owned(),
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            fix: Some(err.fix().to_owned()),
        });
        return Err(err);
    };

    let lead_human = lead_entry.signer;
    let owner_human = owner_entry.signer;
    if lead_human.as_u64() == owner_human.as_u64() {
        let err = LawRefusal::DistinctReviewViolation {
            human_id: lead_human,
            detail: format!(
                "reserved_acts.toml diff dual-signoff violated SoD: {lead_human} signed both §24 law lead and §27 owner"
            ),
        };
        trace.record(LawTraceEvent {
            event: "reserved_diff_signoff",
            world: "law-pure".to_owned(),
            edition_id: "reserved_acts.toml".to_owned(),
            jurisdiction: "Any".to_owned(),
            topic: "reserved-acts".to_owned(),
            verification: "DualSignoff".to_owned(),
            digest: diff.diff_digest,
            outcome: "Refused".to_owned(),
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            fix: Some(err.fix().to_owned()),
        });
        return Err(err);
    }

    // Even with two valid distinct signatures, "a signature never erases a gap": the resulting
    // registry must pass the full M0 gate (all 41 acts, basis + persona on every row, zero UNCL+LegalCited).
    if let Err(mut errs) =
        ReservedLawRegistry::validate_m0_gate(after_acts_toml, interlocks_toml, trace)
    {
        return Err(errs.remove(0));
    }

    trace.record(LawTraceEvent {
        event: "reserved_diff_signoff",
        world: "law-pure".to_owned(),
        edition_id: "reserved_acts.toml".to_owned(),
        jurisdiction: "Any".to_owned(),
        topic: "reserved-acts".to_owned(),
        verification: format!("lead={lead_human},owner={owner_human}"),
        digest: diff.diff_digest,
        outcome: "Approved".to_owned(),
        refusal_code: None,
        exit_code: Some(0),
        fix: None,
    });

    Ok(ApprovedRegistryDiff {
        diff,
        law_lead: lead_entry,
        owner: owner_entry,
    })
}

fn index_raw_act_rows(doc: &fdcare_core::registry::TomlDocument) -> BTreeMap<String, Digest32> {
    let mut map = BTreeMap::new();
    let Some(acts) = doc.get("act").and_then(TomlValue::as_array) else {
        return map;
    };
    for (idx, item) in acts.iter().enumerate() {
        let Some(tbl) = item.as_table() else {
            continue;
        };
        let id = tbl
            .get("id")
            .and_then(TomlValue::as_str)
            .unwrap_or("<missing>");
        let jur = tbl
            .get("jurisdiction")
            .and_then(TomlValue::as_str)
            .unwrap_or("Any");
        let mut stages: Vec<&str> = tbl
            .get("stages")
            .and_then(TomlValue::as_array)
            .map(|a| a.iter().filter_map(TomlValue::as_str).collect())
            .unwrap_or_default();
        stages.sort_unstable();
        let key = if stages.is_empty() {
            format!("{id}@{jur}")
        } else {
            format!("{id}@{jur}[{}]", stages.join(","))
        };
        let row_doc = fdcare_core::registry::TomlDocument { root: tbl.clone() };
        let row_digest = canonical_digest(&row_doc);
        let dedup_key = if map.contains_key(&key) {
            format!("{key}#{idx}")
        } else {
            key
        };
        map.insert(dedup_key, row_digest);
    }
    map
}

fn map_acts_refusal(err: ActsRefusal) -> LawRefusal {
    match err {
        ActsRefusal::MissingPersonaAdapter { act_id, detail } => {
            LawRefusal::MissingPersonaClass { act_id, detail }
        }
        ActsRefusal::SeparationOfDutiesViolation {
            human_id,
            slot_a,
            slot_b,
            act_id,
        } => LawRefusal::DistinctReviewViolation {
            human_id,
            detail: format!(
                "act '{act_id}' slots {} and {} share {human_id}",
                slot_a.as_str(),
                slot_b.as_str()
            ),
        },
        ActsRefusal::RegistryIntegrity {
            rule,
            row_key,
            detail,
        } => LawRefusal::ContractIncomplete {
            rule,
            detail: format!("{row_key}: {detail}"),
        },
        other => LawRefusal::ContractIncomplete {
            rule: "reserved.registry.integrity",
            detail: other.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::edition::{NullLawTraceSink, VecLawTraceSink};

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("crates/fdcare-law lives two levels under repo root")
            .to_path_buf()
    }

    fn load_live_reserved_and_interlocks() -> (String, String) {
        let root = repo_root();
        let acts = fs::read_to_string(root.join("registries/reserved_acts.toml"))
            .expect("read registries/reserved_acts.toml");
        let il = fs::read_to_string(root.join("registries/interlocks.toml"))
            .expect("read registries/interlocks.toml");
        (acts, il)
    }

    #[test]
    fn live_reserved_acts_registry_passes_m0_gate_with_all_41_acts_basis_and_persona() {
        let (acts, il) = load_live_reserved_and_interlocks();
        let mut trace = VecLawTraceSink::new();
        let audit = ReservedLawRegistry::validate_m0_gate(&acts, &il, &mut trace)
            .expect("live reserved_acts.toml must pass GATE-RESERVED-01 M0 audit");
        assert_eq!(audit.appendix_j_acts_covered, 41);
        assert_eq!(audit.total_rows, 50);
        assert_eq!(audit.rows_with_valid_basis, 50);
        assert_eq!(audit.rows_with_valid_persona, 50);
        assert_eq!(audit.uncl_legal_cited_violations, 0);
        assert_eq!(trace.events.len(), 1);
        assert_eq!(trace.events[0].outcome, "Passed");
    }

    #[test]
    fn uncl_row_not_cited_as_reserved() {
        let (acts, il) = load_live_reserved_and_interlocks();
        // Clean repo has 0 violations.
        assert_eq!(
            audit_uncl_not_legal_cited(&acts).expect("clean repo C128"),
            50
        );

        // Plant a UNCL row carrying basis.kind = "LegalCited" on the real registry text.
        let mutated = acts.replacen(
            "basis = { kind = \"LegalIndeterminate\", pack = \"default-unverified\" }",
            "basis = { kind = \"LegalCited\", edition = \"US-TX-PRENEED-2026-SYNTH\" }",
            1,
        );
        let mutated = mutated.replacen(
            "legal_status = \"Indeterminate\"",
            "legal_status = \"Uncl\"",
            1,
        );
        let errs = audit_uncl_not_legal_cited(&mutated)
            .expect_err("UNCL row cited as LegalCited must fail C128 audit");
        assert_eq!(errs[0].code(), 526);
        assert_eq!(errs[0].exit_code(), 8);

        let mut sink = NullLawTraceSink;
        let gate_errs = ReservedLawRegistry::validate_m0_gate(&mutated, &il, &mut sink)
            .expect_err("UNCL + LegalCited must fail GATE-RESERVED-01");
        assert!(gate_errs.iter().any(|e| e.code() == 526));
    }

    #[test]
    fn missing_basis_kind_or_persona_class_fails_registry_check() {
        let (acts, il) = load_live_reserved_and_interlocks();
        let mut sink = NullLawTraceSink;

        // 1. Delete `basis = ...` line from first row -> fails with 526.
        let no_basis = acts.replacen(
            "basis = { kind = \"LegalIndeterminate\", pack = \"default-unverified\" }\n",
            "",
            1,
        );
        assert_ne!(no_basis, acts);
        let basis_errs =
            audit_basis_and_persona_rows(&no_basis).expect_err("row missing basis kind must fail");
        assert_eq!(basis_errs[0].code(), 526);
        assert!(ReservedLawRegistry::validate_m0_gate(&no_basis, &il, &mut sink).is_err());

        // 2. Delete `persona = ...` line from first row -> fails with 636.
        let no_persona = acts.replacen("persona = \"prompt-careful\"\n", "", 1);
        assert_ne!(no_persona, acts);
        let persona_errs = audit_basis_and_persona_rows(&no_persona)
            .expect_err("row missing persona class must fail with 636");
        assert_eq!(persona_errs[0].code(), 636);
        assert_eq!(persona_errs[0].exit_code(), 3);
        let gate_errs = ReservedLawRegistry::validate_m0_gate(&no_persona, &il, &mut sink)
            .expect_err("missing persona must fail GATE-RESERVED-01");
        assert!(gate_errs.iter().any(|e| e.code() == 636));
    }

    #[test]
    fn deleted_reserved_row_resolves_indeterminate_and_remains_reserved() {
        let (acts, il) = load_live_reserved_and_interlocks();
        let reg = ReservedLawRegistry::from_toml(&acts, &il).expect("load real registry");
        let tx = Jurisdiction::parse("US-TX").expect("US-TX");
        let mut trace = VecLawTraceSink::new();

        // Present stage-keyed row (`DispositionReleased`, stage `retort`) resolves Reserved.
        let present = reg.resolve_for_law("DispositionReleased", &tx, Some("retort"), &mut trace);
        assert!(present.is_reserved());
        assert!(!present.is_indeterminate());

        // Deleted row resolves Indeterminate AND stays reserved (never unreserved!).
        let pruned = reg.without_act("DispositionReleased");
        let deleted =
            pruned.resolve_for_law("DispositionReleased", &tx, Some("retort"), &mut trace);
        assert!(deleted.is_reserved());
        assert!(deleted.is_indeterminate());
        assert!(matches!(
            deleted,
            ReservedLawLookup::IndeterminateReserved {
                reason: CoverageGap::RowMissing { .. },
                ..
            }
        ));
    }

    #[test]
    fn registry_diff_requires_law_lead_and_owner() {
        let (before, il) = load_live_reserved_and_interlocks();
        // Produce a legitimate non-empty diff (update persona on one row while staying valid).
        let after = before.replacen(
            "persona = \"prompt-careful\"",
            "persona = \"deliberate-careful\"",
            1,
        );
        assert_ne!(before, after);

        let diff = ReservedRegistryDiff::compute(&before, &after).expect("compute diff");
        assert!(!diff.is_empty());
        assert_eq!(diff.modified_keys.len(), 1);

        let lead = HumanId::mint(24);
        let owner = HumanId::mint(27);
        let ts = DcInstant::from_micros(1_767_225_600_000_000);
        let mut trace = VecLawTraceSink::new();

        let lead_sig = RegistryDiffSignature {
            signer: lead,
            role: SignoffRole::LawLead,
            diff_digest: diff.diff_digest,
            signed_at: ts,
        };
        let owner_sig = RegistryDiffSignature {
            signer: owner,
            role: SignoffRole::ReservedActOwner,
            diff_digest: diff.diff_digest,
            signed_at: ts,
        };

        // 1. Zero signatures refused (317).
        let err0 = approve_registry_diff(diff.clone(), &after, &il, &[], &mut trace)
            .expect_err("0 signatures must be refused");
        assert_eq!(err0.code(), 317);
        assert_eq!(err0.exit_code(), 7);

        // 2. Single signature (LawLead only) refused (317).
        let err1 = approve_registry_diff(
            diff.clone(),
            &after,
            &il,
            std::slice::from_ref(&lead_sig),
            &mut trace,
        )
        .expect_err("single LawLead signature must be refused");
        assert_eq!(err1.code(), 317);

        // 3. Single signature (Owner only) refused (317).
        let err2 = approve_registry_diff(
            diff.clone(),
            &after,
            &il,
            std::slice::from_ref(&owner_sig),
            &mut trace,
        )
        .expect_err("single Owner signature must be refused");
        assert_eq!(err2.code(), 317);

        // 4. Same human signing both roles refused (318 SoD).
        let self_owner = RegistryDiffSignature {
            signer: lead,
            role: SignoffRole::ReservedActOwner,
            diff_digest: diff.diff_digest,
            signed_at: ts,
        };
        let err_sod = approve_registry_diff(
            diff.clone(),
            &after,
            &il,
            &[lead_sig.clone(), self_owner],
            &mut trace,
        )
        .expect_err("same HumanId for both roles must refuse 318");
        assert_eq!(err_sod.code(), 318);
        assert_eq!(err_sod.exit_code(), 7);

        // 5. Tampered diff_digest on signature refused (317).
        let bad_sig = RegistryDiffSignature {
            signer: owner,
            role: SignoffRole::ReservedActOwner,
            diff_digest: Digest32::blake3(b"other-diff"),
            signed_at: ts,
        };
        let err_tamper = approve_registry_diff(
            diff.clone(),
            &after,
            &il,
            &[lead_sig.clone(), bad_sig],
            &mut trace,
        )
        .expect_err("mismatched diff_digest must refuse 317");
        assert_eq!(err_tamper.code(), 317);

        // 6. Both distinct humans signing an INVALID diff (UNCL + LegalCited) still refused ("a signature never erases a gap").
        let invalid_after = before
            .replacen(
                "basis = { kind = \"LegalIndeterminate\", pack = \"default-unverified\" }",
                "basis = { kind = \"LegalCited\", edition = \"US-TX-PRENEED-2026-SYNTH\" }",
                1,
            )
            .replacen(
                "legal_status = \"Indeterminate\"",
                "legal_status = \"Uncl\"",
                1,
            );
        let invalid_diff =
            ReservedRegistryDiff::compute(&before, &invalid_after).expect("invalid diff");
        let inv_lead = RegistryDiffSignature {
            signer: lead,
            role: SignoffRole::LawLead,
            diff_digest: invalid_diff.diff_digest,
            signed_at: ts,
        };
        let inv_owner = RegistryDiffSignature {
            signer: owner,
            role: SignoffRole::ReservedActOwner,
            diff_digest: invalid_diff.diff_digest,
            signed_at: ts,
        };
        let err_gap = approve_registry_diff(
            invalid_diff,
            &invalid_after,
            &il,
            &[inv_lead, inv_owner],
            &mut trace,
        )
        .expect_err("dual signoff must never admit UNCL + LegalCited");
        assert_eq!(err_gap.code(), 526);

        // 7. Distinct §24 law lead + §27 owner over valid diff succeeds!
        let approved = approve_registry_diff(
            diff.clone(),
            &after,
            &il,
            &[lead_sig, owner_sig],
            &mut trace,
        )
        .expect("distinct LawLead + ReservedActOwner on valid diff must succeed");
        assert_eq!(approved.diff().diff_digest, diff.diff_digest);
        assert_eq!(approved.law_lead().signer, lead);
        assert_eq!(approved.owner().signer, owner);
    }
}
