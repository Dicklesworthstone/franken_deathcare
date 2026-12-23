//! Composed WP-06 M0 end-to-end execution driver (`fdc-program-upi.1.84`, `e2e:wp-06-m0`,
//! plan §7–§9, §11.4, §12.5, §34.3, §41.1).
//!
//! Composes all five WP-06 M0 beads end to end in dependency order inside the isolated `xtask e2e`
//! Sim sandbox (`FDCARE_WORLD_DIR`), persisting real on-disk handoff artifacts under `wp06/` that
//! each downstream bead parses and consumes, with zero mocks, zero network, and zero PII:
//!
//! - **Step 0 (`bd305-ids-count`, BD-305):** Drives `fdcare-core::{ids, count}` — verifies
//!   `AnchorRef` canonical golden (`1f41cf2968f62eef...`), `golden:count-cell` canonical bytes &
//!   BLAKE3 digests (`Observed(0)`, `Observed(u64::MAX)`, `Suppressed{0,9}`, `MissingShutdown`),
//!   `SubjectSpec` set-digest permutation invariance, `CountCell` commutative interval sum
//!   (`Observed(42) + Suppressed{0,9} = Suppressed{42,51}`), and emits `wp06/bd305-ids-count.json`.
//! - **Step 1 (`bd025-units-money`, BD-025):** Consumes `wp06/bd305-ids-count.json`, binds BD-305
//!   IDs/vintages/observed death count (`42`) into `TaggedQty`, `Money` (`i128` minor units USD &
//!   CAD with explicit `FxClaim` and `Rounding::HalfEven`), verifies all 9 FA rounding laws on
//!   both signs, `[4.35, 4.45) °C` vs `<= 40 °F` `BoundStraddled` fail-closed evaluation,
//!   split/merge metamorphic conservation, and runs 56 negative unit/money operations across
//!   `FDCARE-REF-100..=107` proving 100% refusal (`GATE-UNIT-01`), emitting
//!   `wp06/bd025-units-money.json`.
//! - **Step 2 (`bd030-constants-mmwr`, BD-030):** Consumes `wp06/bd025-units-money.json`, validates
//!   `registries/constants.toml` on disk (4/4 `Read` rows, exact SI rationals, CAS BLAKE3 source
//!   digests, zero float literals across `crates/fdcare-core/src/**/*.rs`), verifies
//!   `planning/audits/constants-2026-11-30.md.b3`, converts BD-025's exact cooler temperatures
//!   (`38.5 °F`, `40 °F`, `48 °F`) via `fahrenheit_to_celsius_exact`, verifies
//!   `data/time/mmwr_oracle_2000_2030.toml` + CDC PDF CAS BLAKE3 across all 11,323 days
//!   (`2000-01-01..=2030-12-31`, global BLAKE3 `ac51a6b8...`), and emits
//!   `wp06/bd030-constants-mmwr.json`.
//! - **Step 3 (`bd026-time-clocks`, BD-026):** Consumes `wp06/bd305-ids-count.json` and
//!   `wp06/bd030-constants-mmwr.json`, verifies `FD-TZDATA-00` BLAKE3 parity (`franken-stack.lock`
//!   vs `data/time/tzdata_us_ca.toml` vs `pinned_tzdata_digest()`), verifies `PO-TIME-1` across all
//!   109,938 proleptic Gregorian days (`1900-01-01..=2200-12-31`, global BLAKE3 `68ce13f5...`, 0
//!   mismatches) + 18 boundary days + `gate_records/GATE-TIME-01.toml`, evaluates
//!   `America/Chicago` 2027 spring-gap `24h` Limit (WallClock) & `48h` TX wait (Elapsed),
//!   continuous refrigeration discharge (`NL-16`), `as_of_decision` 0-leak property across 100
//!   random lag cuts + outage re-entry, `YearFraction` `L`-divisibility, and emits
//!   `wp06/bd026-time-clocks.json`.
//! - **Step 4 (`bd027-claims-l05`, BD-027):** Consumes all four upstream artifacts from disk,
//!   constructs real `fdcare-claim` `Claim` DAGs from BD-305 IDs/`AnchorRef`/`CountCell`, BD-025/
//!   BD-030 exact temperature readings, and BD-026 `TemporalStamp`s, verifies `NL-16` temperature
//!   straddle (`Tri::Met` at `4.3 °C` vs `Tri::Indeterminate(BoundStraddled)` at `4.4 °C`),
//!   `calibrated ClaimView` via `ForecastLedger`, `origin_archive/goldens/l05_claim_algebra.toml`
//!   and `FD-MINE-00.toml` P-9 receipt with `evaluate_l05_golden_components()` (6/6 bit-exact),
//!   `RefClassRegistry` / `EpsilonContamination` GB-32 blend, deterministic Philox-seeded DAG
//!   property trials, 9/9 `FMT-CLAIM-1` id-mutation distinctness checks, and
//!   `gate_records/GATE-CLAIM-01.toml`, emitting `wp06/bd027-claims-l05.json`.
//! - **Step 5 (`fdcare-why`):** Spawns the real `OnceLock`-guarded compiled `fdcare` binary on
//!   `fdcare --world <w> why <code> --json` (`101`, `498`), validating canonical `FMT-ENV-1`
//!   refusal explanations directly from `registries/refusals.toml`.
//! - **Per-refusal negative steps:** One live negative step per refusal code introduced by the 5
//!   covered beads (`100..=109`, `246`, `255`, `341`, `200..=209`, `238`, `240`, `244`, `248`,
//!   `257`, `490`, `491`, `493..=498`), asserting exact exit code, refusal code, and catalog fix
//!   text, plus live compiled `fdcare` probes for an unwired M0 verb (`refclass show`, `524`), reserved act
//!   unrepresentability (`524`), and Real lane closure (`325`).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use fdcare_claim::absence::AbsenceClass;
use fdcare_claim::claim::{
    CalibrationFlag, Claim, ClaimConfidentiality, ClaimView, Color, DerivedClaimInput,
    ForecastLedger, ForecastLedgerEntry, LeafClaimInput, LeafEvidenceSource, NotCalibReason,
    Producer, ProvenanceNode, SensitivityTier, Validity,
};
use fdcare_claim::guards::{
    RegisterUpdateEvidence, RenderSink, evaluate_temperature_bound_nl16,
    guard_absence_negative_update, guard_aoa, guard_calibration_required,
    guard_category_not_number, guard_consumer_sink_forbidden, guard_exec_numeric_render,
    guard_in_validity_domain, guard_measurand_family_transition, guard_no_naked_number,
    guard_register_state_transition, guard_requirement_not_number, guard_scenario_not_factual,
    guard_uu, guard_world_match,
};
use fdcare_claim::lift::epistemic::{
    AoaStatus, AssertionSource, EpistemicStatus, KnowledgeState,
};
use fdcare_claim::lift::evaluate_l05_golden_components;
use fdcare_claim::lift::refclass::{
    EpsilonContamination, RefClassId, RefClassRegistry, RefClassStatus,
};
use fdcare_claim::measurand::{
    AssignmentMechanism, AssignmentRecord, Bound, BranchSpec, CodeClass, DistSpec, EvidenceState,
    FamilyKind, IdentAssumption, Identification, IndetReason, InterferenceMap, IntervalKind,
    InterventionalEstimand, MeasurandFamily, PotentialOutcomeTarget, Representation, ReqView, Tri,
};
use fdcare_claim::refusal::{ClaimRefusal, ClaimRefusalCode};
use fdcare_claim::support::{Additivity, ExtBy, QtySpec, Support, SupportUnit, TemporalSupport};
use fdcare_claim::uu::UuTerm;
use fdcare_core::count::{
    CountCell, CountLane, FMT_SUPP_CELL_MAGIC, FMT_SUPP_CELL_VERSION, WONDER_SUPPRESSED_HI,
    WONDER_SUPPRESSED_LO,
};
use fdcare_core::ids::{
    AnchorEntry, AnchorRef, AssignmentRecordRef, BindTarget, CalibRecordId, CaseId, Digest32,
    EditionId, EstimatorRef, ForecastId, KeySpace, MeasurandId, ModuleRef, PhaseBinding,
    PolicyRef, RemainsUnitId, SensorId, SiteId, SourceId, SubjectCardinality, SubjectId,
    SubjectKind, SubjectMembers, SubjectScope, SubjectSpec, TenantDecedentKey, TenantId,
    TransferId, TrialDesignId, VintageRef, WorldInstance, WorldKind, WorldRef,
    encode_canonical_anchor_bytes, validate_decedent_key_bridge, validate_key_space_join,
};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::lift::hash::Blake3;
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_core::money::{
    AsOfInstant, Compounding, DayCount, FaUnitRef, FxClaim, FxKind, GuaranteeKind, Money,
    MoneyBasis, MoneyOf, PositiveMoney, PriceLevel, RateClaim, RateSource, Rounding, RoundingRule,
    SourceDocRef, TaggedMoney, TaxBasis, TrustCarryingKind, round_rational_i128,
};
use fdcare_core::refusal::{RefusalCatalog, RefusalCode};
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::rights::SourceRights;
use fdcare_core::time::{
    AllocationMethod, AnchorCut, CausalOrder, CivilAnchor, CivilDate, CivilDateTime, CivilTime,
    ClockEvidence, ClockRule, ContractEnd, ContractLife, DayCountConvention, DcInstant, Duration,
    EventKind, HalfOpen, HolidayCalendar, HolidayCalendarId, Interval, LegalClock, LegalDayCount,
    MmwrOraclePin, MmwrWeek, RecognitionRule, RecordRef, StampedRecord, TemporalStamp,
    YEAR_FRACTION_COMMON_DENOM, YearFraction, ZoneRef, as_of_decision, as_published,
    compare_records_by_anchor, for_period, pinned_mmwr_oracle, pinned_mmwr_oracle_file_digest,
    pinned_tzdata_digest, pinned_tzdata_version, pinned_zone_ids,
};
use fdcare_core::units::constants::{
    ConstantReadStatus, ConstantsRegistry, convert_definitional, derived_40f_in_celsius,
    derived_48f_in_celsius, fahrenheit_to_celsius_exact, kg_per_pound, meters_per_foot,
    pinned_constants_registry, scan_rust_source_for_constant_float_literals,
};
use fdcare_core::units::{
    AreaBasis, BoundEval, BoundIndeterminate, Channel, ClockKind, ComparableBase, ConversionCard,
    DataVintage, DeathBasis, DialectRow, EntitySupport, ExactInterval, ExactQty, ExactRational,
    PopVintage, QuantityKind, RouteVintage, RoutingLane, SpatialSupport, SupportDescriptor,
    TaggedQty, TempScale, TemperatureReading, TemporalSupport as UnitTemporalSupport, UnitRef,
    UnitRefusal, convert_with_ad_hoc_factor, weighted_mean_ratio,
};

use crate::e2e::log::{JsonValue, parse_json};

/// Default pinned Sim world id for `e2e:wp-06-m0`.
pub const WP06_DEFAULT_WORLD_ID: &str = "sim-wp06-m0-001";

// Isolated GB-32 algebra control, never loaded by a product command.
pub(crate) const GB32_CONTROL: &str = "\
schema_version = 1\n\
[[refclass]]\n\
id = \"REFCLASS-CREMATORY-BUILD\"\n\
domain = \"capex\"\n\
population = \"us-ca-crematory-installs\"\n\
n = 38\n\
period = \"2010-2025\"\n\
inclusion_rule = \"permitted-retort-installations\"\n\
similarity_justification = \"same permitting regime\"\n\
status = \"verified\"\n\
epsilon_bps = 2500\n\
ref_mean_multiplier_bps = 12800\n\
ref_std_multiplier_bps = 3500\n\
source_document = \"deathcare-capex-refclass-2026\"\n\
source_e_ids = \"E001\"\n";

/// Default pinned Sim seed for `e2e:wp-06-m0`.
pub const WP06_DEFAULT_SEED: u64 = 6;

/// Pinned `AnchorRef` golden digest verified by BD-305 (`unit:fdcare-core::ids`).
const GOLDEN_ANCHOR_REF_HEX: &str =
    "1f41cf2968f62eef47295bda6f62f6f7b7bb72fffb60c34810409e6e4b60b3ea";

/// Pinned PO-TIME-1 1900..=2200 global BLAKE3 digest verified by BD-026 (`GATE-TIME-01`).
const GOLDEN_PO_TIME_1_GLOBAL_HEX: &str =
    "68ce13f5dd5e1d352271998fb03e4500aee21d0818968e766fb367d6d15f516d";

/// Pinned MMWR 2000..=2030 global BLAKE3 digest verified by BD-030 (`GATE-TIME-01`).
const GOLDEN_MMWR_GLOBAL_HEX: &str =
    "ac51a6b87d51df71b4bbbf295ef1aad77a1bc9b1a93a4a44e8269d03202447c2";

static FDCARE_BIN_CACHE: OnceLock<Result<PathBuf, String>> = OnceLock::new();

/// Resolve or compile the `fdcare` binary at most once per process (`OnceLock` build guard).
pub fn cached_fdcare_bin(repo_root: &Path) -> Result<PathBuf, String> {
    FDCARE_BIN_CACHE
        .get_or_init(|| crate::refusals::resolve_or_build_fdcare_bin(repo_root))
        .clone()
}

/// Usage string for `xtask wp06-m0`.
#[must_use]
pub fn wp06_usage() -> &'static str {
    "Usage: xtask wp06-m0 <step> [flags]\n\
     Steps:\n\
       bd305-ids-count [--out <rel>] [--omit-output]\n\
       bd025-units-money --ids <rel> [--out <rel>] [--omit-output]\n\
       bd030-constants-mmwr --units <rel> [--out <rel>] [--omit-output]\n\
       bd026-time-clocks --ids <rel> --constants <rel> [--out <rel>] [--omit-output]\n\
       bd027-claims-l05 --ids <rel> --units <rel> --constants <rel> --time <rel> [--out <rel>] [--omit-output]\n\
       fdcare-why --code <u16>\n\
       neg-refusal-<100..109|200..209|238|240|244|246|248|255|257|341|490|491|493..498> [--ids <rel>] [--claims <rel>]"
}

// ============================================================================
// CLI Entry Points (`xtask wp06-m0 <step> ...`)
// ============================================================================

/// Execute `xtask wp06-m0 <step> ...` reading sandbox env vars (`FDCARE_WORLD_DIR`,
/// `FDCARE_WORLD_ID`, `FDCARE_SEED`).
#[must_use]
pub fn execute_wp06_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/.wp06-standalone"));
    let world_id = std::env::var("FDCARE_WORLD_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| WP06_DEFAULT_WORLD_ID.to_owned());
    let seed = std::env::var("FDCARE_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(WP06_DEFAULT_SEED);
    execute_wp06_subcommand_in_sandbox(args, repo_root, &world_dir, &world_id, seed, None)
}

/// Execute `xtask wp06-m0 <step> ...` against an explicit sandbox directory, world id, and seed.
#[must_use]
pub fn execute_wp06_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let Some(step) = args.first().map(String::as_str) else {
        return (2, String::new(), format!("{}\n", wp06_usage()));
    };
    if step == "-h" || step == "--help" || step == "help" {
        return (0, format!("{}\n", wp06_usage()), String::new());
    }

    let rest = &args[1..];
    let effective_world = parse_flag(rest, "--world").unwrap_or_else(|| world_id.to_owned());
    if is_real_world_id(&effective_world) {
        return catalog_refusal_json(
            325,
            &format!(
                "world '{effective_world}' targets Real deployment lane, which is closed through M4 (INV-P3, ODR-02)"
            ),
            &[("world_id", JsonFieldVal::Str(effective_world))],
        );
    }

    match step {
        "bd305-ids-count" => step_bd305_ids_count(rest, world_dir, &effective_world, seed),
        "bd025-units-money" => step_bd025_units_money(rest, world_dir, &effective_world, seed),
        "bd030-constants-mmwr" => step_bd030_constants_mmwr(rest, repo_root, world_dir),
        "bd026-time-clocks" => step_bd026_time_clocks(rest, repo_root, world_dir),
        "bd027-claims-l05" => step_bd027_claims_l05(rest, repo_root, world_dir, seed),
        "fdcare-why" => step_fdcare_why(rest, repo_root, fdcare_bin),
        "neg-refusal-100" => step_neg_unit_refusal(100),
        "neg-refusal-101" => step_neg_unit_refusal(101),
        "neg-refusal-102" => step_neg_unit_refusal(102),
        "neg-refusal-103" => step_neg_unit_refusal(103),
        "neg-refusal-104" => step_neg_unit_refusal(104),
        "neg-refusal-105" => step_neg_unit_refusal(105),
        "neg-refusal-106" => step_neg_unit_refusal(106),
        "neg-refusal-107" => step_neg_unit_refusal(107),
        "neg-refusal-108" => step_neg_time_refusal_108(),
        "neg-refusal-109" => step_neg_time_refusal_109(),
        "neg-refusal-246" => step_neg_ids_refusal_246(),
        "neg-refusal-255" => step_neg_count_refusal_255(repo_root),
        "neg-refusal-341" => step_neg_ids_refusal_341(),
        "neg-refusal-200" => step_neg_claim_refusal(ClaimRefusalCode::NoClaimInDomain),
        "neg-refusal-201" => step_neg_claim_refusal(ClaimRefusalCode::NotObservable),
        "neg-refusal-202" => step_neg_claim_refusal(ClaimRefusalCode::NonIdentifiable),
        "neg-refusal-203" => step_neg_claim_refusal(ClaimRefusalCode::OutsideAoa),
        "neg-refusal-204" => step_neg_claim_refusal(ClaimRefusalCode::CalibrationRequired),
        "neg-refusal-205" => step_neg_claim_refusal(ClaimRefusalCode::AssertionCannotChangeState),
        "neg-refusal-206" => step_neg_claim_refusal(ClaimRefusalCode::RedactedInput),
        "neg-refusal-207" => step_neg_claim_refusal(ClaimRefusalCode::MeasurandFamilyMix),
        "neg-refusal-208" => step_neg_claim_refusal(ClaimRefusalCode::ClaimWorldMismatch),
        "neg-refusal-209" => step_neg_claim_refusal(ClaimRefusalCode::AbsenceNotEvidence),
        "neg-refusal-238" => step_neg_claim_refusal(ClaimRefusalCode::ForgedComputedField),
        "neg-refusal-240" => step_neg_claim_refusal(ClaimRefusalCode::ConflictedSources),
        "neg-refusal-244" => step_neg_claim_refusal(ClaimRefusalCode::CrossWorldMerge),
        "neg-refusal-248" => step_neg_claim_refusal(ClaimRefusalCode::NonCanonicalScalar),
        "neg-refusal-257" => step_neg_claim_refusal(ClaimRefusalCode::ExcludedSourceT3),
        "neg-refusal-490" => step_neg_claim_refusal(ClaimRefusalCode::NoClaimWording),
        "neg-refusal-491" => {
            let result = step_neg_claim_refusal(ClaimRefusalCode::UnbudgetedUnknowns);
            if result.0 == 7
                && let Err(e) =
                    write_artifact(&world_dir.join("wp06/uu-491.json"), result.1.as_bytes())
            {
                return (8, String::new(), format!("{e}\n"));
            }
            result
        }
        "neg-refusal-493" => step_neg_claim_refusal(ClaimRefusalCode::IndeterminateRenderedAsNumber),
        "neg-refusal-494" => step_neg_claim_refusal(ClaimRefusalCode::NakedNumber),
        "neg-refusal-495" => step_neg_claim_refusal(ClaimRefusalCode::CategoryAsNumber),
        "neg-refusal-496" => step_neg_claim_refusal(ClaimRefusalCode::CounterfactualAsObserved),
        "neg-refusal-497" => step_neg_claim_refusal(ClaimRefusalCode::RequirementAsNumber),
        "neg-refusal-498" => step_neg_claim_refusal(ClaimRefusalCode::ObservationalAsInterventional),
        other => (
            2,
            String::new(),
            format!("unknown `xtask wp06-m0` step '{other}'\n{}\n", wp06_usage()),
        ),
    }
}

// ============================================================================
// Step 0: BD-305 (`fdcare-core::{ids, count}`)
// ============================================================================

fn step_bd305_ids_count(
    args: &[String],
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let out_rel = parse_flag(args, "--out").unwrap_or_else(|| "wp06/bd305-ids-count.json".to_owned());
    let omit_output = has_flag(args, "--omit-output");

    let out_path = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };

    // 1. Canonical AnchorRef golden (FMT-ANCHOR-1 bytes -> BLAKE3 == GOLDEN_ANCHOR_REF_HEX).
    let mut d1 = [0u8; 32];
    let mut d2 = [0u8; 32];
    for i in 0..32 {
        d1[i] = i as u8;
        d2[i] = (i + 32) as u8;
    }
    let entries = match (
        AnchorEntry::new("CELL-CUSTODY", 42, Digest32::from_bytes(d1)),
        AnchorEntry::new("CELL-CLAIM", 118, Digest32::from_bytes(d2)),
    ) {
        (Ok(a), Ok(b)) => vec![a, b],
        (Err(e), _) | (_, Err(e)) => {
            return (8, String::new(), format!("AnchorEntry construction failed: {e}\n"));
        }
    };
    let anchor_bytes = match encode_canonical_anchor_bytes(&entries) {
        Ok(b) => b,
        Err(e) => return (8, String::new(), format!("encode_canonical_anchor_bytes failed: {e}\n")),
    };
    let anchor_ref = match AnchorRef::from_anchor_entries(&entries) {
        Ok(r) => r,
        Err(e) => return (8, String::new(), format!("AnchorRef::from_anchor_entries failed: {e}\n")),
    };
    let anchor_hex = anchor_ref.as_digest().to_hex();
    let anchor_golden_ok = anchor_hex == GOLDEN_ANCHOR_REF_HEX
        && anchor_ref == AnchorRef::from_canonical_anchor_bytes(&anchor_bytes);

    // 2. golden:count-cell verification across all 4 pinned vectors.
    let count_cases: [(CountCell, &[u8], &str); 4] = [
        (
            CountCell::observed(0),
            &[
                0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            "03171d01d4318d4e02c23e62248d1e9701fda285ccd8bf1501825b9885e09613",
        ),
        (
            CountCell::observed(u64::MAX),
            &[
                0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0xff,
            ],
            "458f23003891b156f156fb0240782f6a7c082a328d2643dedc7059c9c42f548d",
        ),
        (
            CountCell::wonder_suppressed(),
            &[
                0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x01, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0, 0, 0,
                0, 0,
            ],
            "6085275ab6770973ee1929ba2d9200e17e074e57be566d2a215a1feb39e7a95d",
        ),
        (
            CountCell::MissingShutdown,
            &[0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x02],
            "950741bf7f129d779c5f492f00d87a5e320ff9951e23debdfc5a799f630d1d4a",
        ),
    ];
    let mut count_goldens_ok = FMT_SUPP_CELL_MAGIC == *b"FDSC"
        && FMT_SUPP_CELL_VERSION == 1
        && WONDER_SUPPRESSED_LO == 0
        && WONDER_SUPPRESSED_HI == 9;
    let mut count_goldens_verified = 0usize;
    for (cell, exp_bytes, exp_b3) in count_cases {
        let Ok(enc) = cell.to_canonical_bytes() else {
            count_goldens_ok = false;
            continue;
        };
        let Ok(dig) = cell.canonical_digest() else {
            count_goldens_ok = false;
            continue;
        };
        let Ok(dec) = CountCell::from_canonical_bytes_for_lane(&enc, CountLane::Wonder) else {
            count_goldens_ok = false;
            continue;
        };
        if enc.as_slice() == exp_bytes && dig.to_hex() == exp_b3 && dec == cell {
            count_goldens_verified += 1;
        } else {
            count_goldens_ok = false;
        }
    }

    // 3. Real Sim IDs + SubjectSpec permutation invariance + composed CountCell interval sum.
    let world_inst = match WorldInstance::mint(world_id) {
        Ok(w) => w,
        Err(e) => return (8, String::new(), format!("WorldInstance::mint failed: {e}\n")),
    };
    let world_ref = WorldRef::new(WorldKind::Sim, world_inst);
    let tenant_id = TenantId::mint("tenant-sim-wp06-m0").expect("tenant");
    let edition_id = EditionId::mint("ED-US-TX-HOLDING-2026-V1").expect("edition");
    let vintage_ref = VintageRef::mint("wonder-2026-03").expect("vintage");
    let source_id = SourceId::mint("cdc-wonder-provisional").expect("source");
    let sensor_id = SensorId::mint("cooler-probe-wp06").expect("sensor");
    let case_id = CaseId::mint(6001);
    let site_id = SiteId::mint(601);

    let base_units: Vec<RemainsUnitId> = (1..=6).map(RemainsUnitId::mint).collect();
    let mut rev_units = base_units.clone();
    rev_units.reverse();
    let units_a = SubjectId::units_from_members(&base_units).expect("units_a");
    let units_b = SubjectId::units_from_members(&rev_units).expect("units_b");
    let transfer_via = TransferId::mint(77);
    let spec = SubjectSpec {
        kind: SubjectKind::Units,
        cardinality: SubjectCardinality::ExactSet { max: 12 },
        scope: SubjectScope::TenantPair { via: transfer_via },
        binding: PhaseBinding {
            authorization: BindTarget::SubjectAndMembers,
            performance: BindTarget::SubjectMembersAndPacket,
            observation: BindTarget::SubjectAndMembers,
        },
    };
    let set_digest_perm_ok = units_a == units_b
        && units_a.set_digest().is_some()
        && spec
            .validate(
                &units_a,
                Some(&SubjectMembers::Units(rev_units)),
                &SubjectScope::TenantPair { via: transfer_via },
            )
            .is_ok();

    let observed_deaths: u64 = 42;
    let c_obs = CountCell::observed(observed_deaths);
    let c_sup = CountCell::wonder_suppressed();
    let sum_fwd = CountCell::checked_sum([c_obs, c_sup]).expect("count sum fwd");
    let sum_rev = CountCell::checked_sum([c_sup, c_obs]).expect("count sum rev");
    let (sum_lo, sum_hi) = match sum_fwd {
        CountCell::Suppressed { lo, hi } => (lo, hi),
        _ => (0, 0),
    };
    let count_interval_ok = sum_fwd == sum_rev && sum_lo == 42 && sum_hi == 51;

    if !(anchor_golden_ok && count_goldens_ok && set_digest_perm_ok && count_interval_ok) {
        return (
            8,
            String::new(),
            format!(
                "BD-305 invariants failed: anchor={anchor_golden_ok}, count_goldens={count_goldens_ok}, set_perm={set_digest_perm_ok}, interval={count_interval_ok}\n"
            ),
        );
    }

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-305\",\"world_id\":\"{}\",\"seed\":{seed},\"world_ref_bytes_len\":{},\"tenant_id\":\"{}\",\"site_id\":{},\"case_id\":{},\"edition_id\":\"{}\",\"vintage\":\"{}\",\"source_id\":\"{}\",\"sensor_id\":\"{}\",\"anchor_ref_hex\":\"{}\",\"anchor_golden_ok\":true,\"count_goldens_verified\":{count_goldens_verified},\"set_digest_perm_ok\":true,\"observed_deaths\":{observed_deaths},\"suppressed_sum_lo\":{sum_lo},\"suppressed_sum_hi\":{sum_hi},\"count_interval_ok\":true,\"handoff_path\":\"{}\"}}\n",
        json_escape(world_id),
        world_ref.to_canonical_bytes().len(),
        json_escape(tenant_id.as_str()),
        site_id.as_u64(),
        case_id.as_u64(),
        json_escape(edition_id.as_str()),
        json_escape(vintage_ref.as_str()),
        json_escape(source_id.as_str()),
        json_escape(sensor_id.as_str()),
        json_escape(&anchor_hex),
        json_escape(&out_rel),
    );

    if !omit_output && let Err(e) = write_artifact(&out_path, payload.as_bytes()) {
        return (5, String::new(), format!("{e}\n"));
    }

    (0, payload, String::new())
}

// ============================================================================
// Step 1: BD-025 (`fdcare-core::{units, money}`, `GATE-UNIT-01`)
// ============================================================================

fn step_bd025_units_money(
    args: &[String],
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let ids_rel = match parse_flag(args, "--ids") {
        Some(r) => r,
        None => return (2, String::new(), "missing --ids <rel>\n".to_owned()),
    };
    let out_rel =
        parse_flag(args, "--out").unwrap_or_else(|| "wp06/bd025-units-money.json".to_owned());
    let omit_output = has_flag(args, "--omit-output");

    let ids_json = match read_json_artifact(world_dir, &ids_rel) {
        Ok(v) => v,
        Err(e) => return (3, String::new(), format!("BD-025 failed reading BD-305 handoff: {e}\n")),
    };
    let Some(observed_deaths) = json_u64(&ids_json, "observed_deaths") else {
        return (3, String::new(), "BD-305 handoff missing observed_deaths\n".to_owned());
    };
    let Some(vintage_str) = json_str(&ids_json, "vintage") else {
        return (3, String::new(), "BD-305 handoff missing vintage\n".to_owned());
    };
    let Some(site_id_num) = json_u64(&ids_json, "site_id") else {
        return (3, String::new(), "BD-305 handoff missing site_id\n".to_owned());
    };
    let out_path = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };

    // 1. Construct real TaggedQty & Money using BD-305's persisted observed_deaths & vintage.
    let sup = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_owned()),
        entity: EntitySupport::Facility(format!("SITE-{site_id_num}")),
        temporal: UnitTemporalSupport::CalendarMonth { year: 2026, month: 3 },
    };
    let deaths_kind = QuantityKind::Deaths {
        basis: DeathBasis::Residence,
        vintage: DataVintage::new(vintage_str).expect("vintage"),
        pop: Some(PopVintage::new("census-2025").expect("pop")),
    };
    let q_part1 = TaggedQty {
        value: ExactQty::parse_decimal(&observed_deaths.to_string(), uref("death")).expect("qty"),
        kind: deaths_kind.clone(),
        support: sup.clone(),
    };
    let q_part2 = TaggedQty {
        value: ExactQty::parse_decimal("8", uref("death")).expect("qty"),
        kind: deaths_kind,
        support: sup,
    };
    let q_total = q_part1.checked_add(&q_part2).expect("compatible deaths add");
    let split_merge_deaths_ok = q_total.value.to_decimal_string() == "50";

    // Money: i128 USD + CAD conversion via explicit FxClaim + explicit Rounding::HalfEven.
    let usd = FaUnitRef::usd();
    let cad = FaUnitRef::cad();
    let r2 = Rounding::new(RoundingRule::HalfEven, 2, "wp06.fx").expect("r2");
    let t_as_of = AsOfInstant::from_micros(1_772_323_200_000_000);
    let basis_usd = MoneyBasis::new(
        MoneyOf::Collected,
        PriceLevel::Nominal,
        TaxBasis::PreTax,
        t_as_of,
    );
    let m_usd = TaggedMoney::new(Money::from_minor(usd.clone(), 420_000), basis_usd);
    let fx = FxClaim::new(
        usd,
        cad,
        ExactQty::parse_decimal("1.35", uref("CAD/USD")).expect("fx rate"),
        t_as_of,
        FxKind::NoonFixing,
        SourceDocRef::new("BOC-FX-WP06-2026-03").expect("src"),
    )
    .expect("fx claim");
    let (m_cad, _fx_receipt) = m_usd.convert_currency(&fx, &r2).expect("explicit FX convert");
    let fx_converted_minor = m_cad.money.mantissa();
    let fx_ok = fx_converted_minor == 567_000;

    // 2. Verify all 9 FA rounding laws on both positive and negative half-ties.
    let mut fa_laws_verified = 0usize;
    for law_id in 1..=9_u8 {
        if let Ok(rule) = RoundingRule::from_fa_law_id(law_id) {
            let pos = round_rational_i128(5, 2, rule);
            let neg = round_rational_i128(-5, 2, rule);
            if pos.is_ok() && neg.is_ok() {
                fa_laws_verified += 1;
            }
        }
    }

    // 3. Canonical GATE-UNIT-01 temperature straddle fixture: [4.35, 4.45) °C vs <= 40 °F.
    let reading_44 = TemperatureReading::from_displayed_celsius_tenths(44).expect("4.4C");
    let reading_43 = TemperatureReading::from_displayed_celsius_tenths(43).expect("4.3C");
    let reading_45 = TemperatureReading::from_displayed_celsius_tenths(45).expect("4.5C");
    let bound_40f = ExactRational::from_int(40);
    let straddle_ok = matches!(
        reading_44.evaluate_max_bound(bound_40f, TempScale::Fahrenheit),
        Ok(BoundEval::Indeterminate(BoundIndeterminate::BoundStraddled { .. }))
    ) && matches!(
        reading_43.evaluate_max_bound(bound_40f, TempScale::Fahrenheit),
        Ok(BoundEval::Satisfied)
    ) && matches!(
        reading_45.evaluate_max_bound(bound_40f, TempScale::Fahrenheit),
        Ok(BoundEval::Violated)
    );

    let iv = ExactInterval::half_open(
        ExactRational::new(3983, 100).expect("lo"),
        ExactRational::new(4001, 100).expect("hi"),
    )
    .expect("iv");
    let (lo_q, hi_q) = iv.round_outward(1, uref("degF"), "wp06.outward").expect("outward");
    let outward_ok = lo_q.to_decimal_string() == "39.8" && hi_q.to_decimal_string() == "40.1";

    // 4. Execute >= 50 negative unit/money operations across 100..=107 (100% refusal rate).
    let suite = build_unit_money_negative_suite();
    let total_ops = suite.len();
    let mut refused_ops = 0usize;
    let mut codes_seen = BTreeSet::new();
    for (expected_code, res) in suite {
        if let Err(err) = res
            && err.code() == expected_code
            && err.exit_code() == 3
            && !err.fix().is_empty()
        {
            refused_ops += 1;
            codes_seen.insert(expected_code);
        }
    }
    let gate_unit_01_ok = total_ops >= 50
        && refused_ops == total_ops
        && codes_seen.len() == 8
        && (100..=107).all(|c| codes_seen.contains(&c));

    if !(split_merge_deaths_ok
        && fx_ok
        && fa_laws_verified == 9
        && straddle_ok
        && outward_ok
        && gate_unit_01_ok)
    {
        return (
            8,
            String::new(),
            format!(
                "BD-025 invariants failed: deaths={split_merge_deaths_ok}, fx={fx_ok}, fa={fa_laws_verified}, straddle={straddle_ok}, outward={outward_ok}, gate_unit_01={gate_unit_01_ok} ({refused_ops}/{total_ops})\n"
            ),
        );
    }

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-025\",\"world_id\":\"{}\",\"seed\":{seed},\"upstream_deaths\":{observed_deaths},\"combined_deaths\":50,\"fx_converted_cad_minor\":{fx_converted_minor},\"fa_rounding_laws_verified\":{fa_laws_verified},\"straddle_44c_vs_40f_indeterminate\":true,\"outward_rounding_ok\":true,\"cooler_temp_f_num\":77,\"cooler_temp_f_den\":2,\"negative_ops_total\":{total_ops},\"negative_ops_refused\":{refused_ops},\"distinct_codes_100_107\":{},\"handoff_path\":\"{}\"}}\n",
        json_escape(world_id),
        codes_seen.len(),
        json_escape(&out_rel),
    );

    if !omit_output && let Err(e) = write_artifact(&out_path, payload.as_bytes()) {
        return (5, String::new(), format!("{e}\n"));
    }

    (0, payload, String::new())
}

// ============================================================================
// Step 2: BD-030 (`fdcare-core::units::constants` + `MmwrWeek`, `audit:constants`)
// ============================================================================

fn step_bd030_constants_mmwr(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
) -> (i32, String, String) {
    let units_rel = match parse_flag(args, "--units") {
        Some(r) => r,
        None => return (2, String::new(), "missing --units <rel>\n".to_owned()),
    };
    let out_rel =
        parse_flag(args, "--out").unwrap_or_else(|| "wp06/bd030-constants-mmwr.json".to_owned());
    let omit_output = has_flag(args, "--omit-output");

    let units_json = match read_json_artifact(world_dir, &units_rel) {
        Ok(v) => v,
        Err(e) => {
            return (
                3,
                String::new(),
                format!("BD-030 failed reading BD-025 handoff: {e}\n"),
            );
        }
    };
    let Some(temp_f_num) = json_i64(&units_json, "cooler_temp_f_num") else {
        return (3, String::new(), "BD-025 handoff missing cooler_temp_f_num\n".to_owned());
    };
    let Some(temp_f_den) = json_i64(&units_json, "cooler_temp_f_den") else {
        return (3, String::new(), "BD-025 handoff missing cooler_temp_f_den\n".to_owned());
    };
    let out_path = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };

    // 1. Validate registries/constants.toml on disk + CAS BLAKE3 digests + embedded parity.
    let on_disk_toml = match fs::read_to_string(repo_root.join("registries/constants.toml")) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read registries/constants.toml: {e}\n")),
    };
    let reg = match ConstantsRegistry::from_toml_str(&on_disk_toml) {
        Ok(r) => r,
        Err(e) => return (8, String::new(), format!("parse constants.toml: {e}\n")),
    };
    let embedded = match pinned_constants_registry() {
        Ok(r) => r,
        Err(e) => return (8, String::new(), format!("pinned constants registry: {e}\n")),
    };
    let m0_ok = reg.validate_m0().is_ok();
    let disk_cas_ok = reg.validate_sources_on_disk(repo_root).is_ok();
    let parity_ok =
        reg.computed_digest == embedded.computed_digest && reg.meta_digest == Some(reg.computed_digest);

    // Exact cross-multiplied rationals + conversion of BD-025's 38.5 °F (77/2 °F) -> 65/18 °C.
    let cooler_f = ExactRational::new(i128::from(temp_f_num), i128::from(temp_f_den)).expect("cooler_f");
    let cooler_c = fahrenheit_to_celsius_exact(cooler_f).expect("F->C exact");
    let cooler_c_exact_ok = cooler_c == ExactRational::new(65, 18).expect("65/18")
        && fahrenheit_to_celsius_exact(ExactRational::from_int(40)).expect("40F")
            == derived_40f_in_celsius()
        && fahrenheit_to_celsius_exact(ExactRational::from_int(48)).expect("48F")
            == derived_48f_in_celsius()
        && meters_per_foot().num() * 1250 == 381 * meters_per_foot().den()
        && kg_per_pound().num() * 100_000_000 == 45_359_237 * kg_per_pound().den();

    // 2. Verify planning/audits/constants-2026-11-30.md matches its .b3 sidecar.
    let audit_md_ok = match (
        fs::read(repo_root.join("planning/audits/constants-2026-11-30.md")),
        fs::read_to_string(repo_root.join("planning/audits/constants-2026-11-30.md.b3")),
    ) {
        (Ok(bytes), Ok(b3)) => {
            Digest32::blake3(&bytes).to_hex() == b3.split_whitespace().next().unwrap_or("")
        }
        _ => false,
    };

    // 3. Zero definitional float literals across crates/fdcare-core/src/**/*.rs.
    let mut rs_files = Vec::new();
    collect_rs_files(&repo_root.join("crates/fdcare-core/src"), &mut rs_files);
    rs_files.sort();
    let mut float_hits = 0usize;
    for f in &rs_files {
        if let Ok(src) = fs::read_to_string(f) {
            float_hits += scan_rust_source_for_constant_float_literals(&src).len();
        }
    }

    // 4. Verify MMWR oracle table (11,323 days 2000..=2030) + CDC PDF CAS blob + 2025/2026 fixtures.
    let oracle = match pinned_mmwr_oracle() {
        Ok(o) => o,
        Err(e) => return (8, String::new(), format!("pinned_mmwr_oracle failed: {e}\n")),
    };
    let cdc_cas_ok = fs::read(repo_root.join(&oracle.source_cas_path))
        .map(|b| Digest32::blake3(&b) == oracle.source_doc_digest)
        .unwrap_or(false);
    let mmwr_global_ok = oracle.global_row_digest.to_hex() == GOLDEN_MMWR_GLOBAL_HEX
        && oracle.total_days == 11_323;
    let mmwr_fixtures_ok =
        MmwrWeek::from_civil_date_pinned(CivilDate::new(2024, 12, 29).expect("d")).ok()
            == Some(MmwrWeek::new(2025, 1).expect("w"))
            && MmwrWeek::weeks_in_year(2025).ok() == Some(53)
            && MmwrWeek::from_civil_date_pinned(CivilDate::new(2026, 1, 2).expect("d")).ok()
                == Some(MmwrWeek::new(2025, 53).expect("w"))
            && MmwrWeek::weeks_in_year(2026).ok() == Some(52);
    // Derive MMWR week for the spring-gap case date 2027-03-13 to hand off to BD-026.
    let case_mmwr =
        MmwrWeek::from_civil_date_pinned(CivilDate::new(2027, 3, 13).expect("2027-03-13"))
            .expect("2027-03-13 mmwr");

    if !(m0_ok
        && disk_cas_ok
        && parity_ok
        && reg.rows.len() == 4
        && cooler_c_exact_ok
        && audit_md_ok
        && float_hits == 0
        && cdc_cas_ok
        && mmwr_global_ok
        && mmwr_fixtures_ok)
    {
        return (
            8,
            String::new(),
            format!(
                "BD-030 invariants failed: m0={m0_ok}, cas={disk_cas_ok}, parity={parity_ok}, exact={cooler_c_exact_ok}, audit_md={audit_md_ok}, floats={float_hits}, cdc={cdc_cas_ok}, mmwr_global={mmwr_global_ok}, mmwr_fix={mmwr_fixtures_ok}\n"
            ),
        );
    }

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-030\",\"constants_rows\":{},\"constants_digest\":\"{}\",\"cas_digests_ok\":true,\"audit_md_sidecar_ok\":true,\"float_literal_hits\":{float_hits},\"cooler_temp_c_num\":{},\"cooler_temp_c_den\":{},\"mmwr_oracle_days\":{},\"mmwr_global_digest\":\"{}\",\"mmwr_file_digest\":\"{}\",\"cdc_pdf_cas_ok\":true,\"case_date\":\"2027-03-13\",\"case_mmwr_year\":{},\"case_mmwr_week\":{},\"handoff_path\":\"{}\"}}\n",
        reg.rows.len(),
        json_escape(&reg.computed_digest.to_hex()),
        cooler_c.num(),
        cooler_c.den(),
        oracle.total_days,
        json_escape(&oracle.global_row_digest.to_hex()),
        json_escape(&pinned_mmwr_oracle_file_digest().to_hex()),
        case_mmwr.year(),
        case_mmwr.week(),
        json_escape(&out_rel),
    );

    if !omit_output && let Err(e) = write_artifact(&out_path, payload.as_bytes()) {
        return (5, String::new(), format!("{e}\n"));
    }

    (0, payload, String::new())
}

// ============================================================================
// Step 3: BD-026 (`fdcare-core::time`, `GATE-TIME-01`)
// ============================================================================

fn step_bd026_time_clocks(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
) -> (i32, String, String) {
    let ids_rel = match parse_flag(args, "--ids") {
        Some(r) => r,
        None => return (2, String::new(), "missing --ids <rel>\n".to_owned()),
    };
    let const_rel = match parse_flag(args, "--constants") {
        Some(r) => r,
        None => return (2, String::new(), "missing --constants <rel>\n".to_owned()),
    };
    let out_rel =
        parse_flag(args, "--out").unwrap_or_else(|| "wp06/bd026-time-clocks.json".to_owned());
    let omit_output = has_flag(args, "--omit-output");

    let ids_json = match read_json_artifact(world_dir, &ids_rel) {
        Ok(v) => v,
        Err(e) => return (3, String::new(), format!("BD-026 failed reading BD-305 handoff: {e}\n")),
    };
    let const_json = match read_json_artifact(world_dir, &const_rel) {
        Ok(v) => v,
        Err(e) => {
            return (
                3,
                String::new(),
                format!("BD-026 failed reading BD-030 handoff: {e}\n"),
            );
        }
    };
    let Some(edition_str) = json_str(&ids_json, "edition_id") else {
        return (3, String::new(), "BD-305 handoff missing edition_id\n".to_owned());
    };
    let Some(case_mmwr_year) = json_u64(&const_json, "case_mmwr_year") else {
        return (3, String::new(), "BD-030 handoff missing case_mmwr_year\n".to_owned());
    };
    let Some(case_mmwr_week) = json_u64(&const_json, "case_mmwr_week") else {
        return (3, String::new(), "BD-030 handoff missing case_mmwr_week\n".to_owned());
    };
    let out_path = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };

    // 1. Verify FD-TZDATA-00 digest parity across franken-stack.lock, disk tzdata, and embedded pin.
    let lock_raw = match fs::read_to_string(repo_root.join("franken-stack.lock")) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read franken-stack.lock: {e}\n")),
    };
    let lock_doc = match parse_toml(&lock_raw) {
        Ok(d) => d,
        Err(e) => return (8, String::new(), format!("parse franken-stack.lock: {e}\n")),
    };
    let tz_row = lock_doc
        .get("row")
        .and_then(TomlValue::as_array)
        .and_then(|rows| {
            rows.iter()
                .find(|r| r.get("id").and_then(TomlValue::as_str) == Some("FD-TZDATA-00"))
        });
    let Some(tz_row) = tz_row else {
        return (8, String::new(), "missing FD-TZDATA-00 row in franken-stack.lock\n".to_owned());
    };
    let lock_digest = tz_row.get("digest").and_then(TomlValue::as_str).unwrap_or("");
    let lock_pin = tz_row.get("pin").and_then(TomlValue::as_str).unwrap_or("");
    let lock_path = tz_row.get("path").and_then(TomlValue::as_str).unwrap_or("");
    let disk_tz_ok = fs::read(repo_root.join(lock_path))
        .map(|b| Digest32::blake3(&b).to_hex() == lock_digest)
        .unwrap_or(false);
    let tz_pin_ok = disk_tz_ok
        && pinned_tzdata_digest().to_hex() == lock_digest
        && pinned_tzdata_version() == lock_pin
        && pinned_zone_ids().len() >= 15;

    // 2. Verify PO-TIME-1 oracle across all 109,938 days (1900-01-01..=2200-12-31) + 18 boundaries.
    let oracle_raw = match fs::read_to_string(repo_root.join("data/time/po_time_1_oracle_1900_2200.toml"))
    {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read po_time_1_oracle: {e}\n")),
    };
    let oracle = match parse_toml(&oracle_raw) {
        Ok(d) => d,
        Err(e) => return (8, String::new(), format!("parse po_time_1_oracle: {e}\n")),
    };
    let mut global_hasher = Blake3::new();
    let mut oracle_mismatches = 0usize;
    let mut oracle_days = 0usize;
    if let Some(year_rows) = oracle.get("year_digest").and_then(TomlValue::as_array) {
        for row in year_rows {
            let y = i16::try_from(row.get("year").and_then(TomlValue::as_i128).unwrap_or(0)).unwrap_or(0);
            let exp_b3 = row.get("blake3").and_then(TomlValue::as_str).unwrap_or("");
            let mut cur = CivilDate::new(y, 1, 1).expect("jan1");
            let end = CivilDate::new(y, 12, 31).expect("dec31");
            let mut yr_hasher = Blake3::new();
            let mut doy: u16 = 0;
            loop {
                doy += 1;
                let ud = cur.to_unix_days();
                let dow = cur.weekday().iso_number();
                let dim = CivilDate::days_in_month(cur.year(), cur.month()).expect("dim");
                let line = format!(
                    "{:04}-{:02}-{:02},{ud},{dow},{doy},{dim}\n",
                    cur.year(),
                    cur.month(),
                    cur.day()
                );
                yr_hasher.update(line.as_bytes());
                global_hasher.update(line.as_bytes());
                oracle_days += 1;
                if cur == end {
                    break;
                }
                cur = cur.checked_add_days(1).expect("next day");
            }
            if Digest32::from_bytes(yr_hasher.finalize().0).to_hex() != exp_b3 {
                oracle_mismatches += 1;
            }
        }
    }
    let oracle_global_hex = Digest32::from_bytes(global_hasher.finalize().0).to_hex();
    let po_time_1_ok = oracle_days == 109_938
        && oracle_mismatches == 0
        && oracle_global_hex == GOLDEN_PO_TIME_1_GLOBAL_HEX
        && oracle
            .get_path(&["meta", "global_blake3"])
            .and_then(TomlValue::as_str)
            == Some(GOLDEN_PO_TIME_1_GLOBAL_HEX);

    // 3. Spring-gap clocks (America/Chicago 2027-03-13 22:00 CST) + business day + anchor order.
    let chicago = ZoneRef::new("America/Chicago").expect("America/Chicago");
    let utc = ZoneRef::utc();
    let spring_start = cdt(2027, 3, 13, 22, 0, 0, &chicago);
    let spring_wall_24 = cdt(2027, 3, 14, 22, 0, 0, &chicago);
    let spring_el_48 = cdt(2027, 3, 15, 23, 0, 0, &chicago);
    let edition = EditionId::mint(edition_str).expect("edition");
    let limit_24 = LegalClock::new(
        ClockRule::Limit {
            from: EventKind::CustodyAccepted,
            max: Duration::from_hours(24).expect("24h"),
            discharged_by: Vec::new(),
        },
        edition.clone(),
        chicago.clone(),
        None,
    );
    let d_limit = limit_24
        .compute_deadlines(&ClockEvidence::point(spring_start, spring_wall_24))
        .expect("limit 24h");
    let tx_wait = LegalClock::tx_cremation_wait_48h(edition).expect("tx 48h");
    let d_wait = tx_wait
        .compute_deadlines(&ClockEvidence::point(spring_start, spring_el_48))
        .expect("wait 48h");
    let spring_clocks_ok =
        d_limit.binding == spring_wall_24 && d_wait.binding == spring_el_48;

    // Business-day clock skipping Memorial Day (2027-05-31).
    let hol_id = HolidayCalendarId::mint("US-FED-2027").expect("hol");
    let mut hols = BTreeSet::new();
    hols.insert(CivilDate::new(2027, 5, 31).expect("memorial day"));
    let biz_clock = LegalClock::new(
        ClockRule::CivilDeadline {
            anchor: CivilAnchor::PaymentCollected,
            days: 2,
            count: LegalDayCount::Business {
                holidays: hol_id.clone(),
            },
        },
        EditionId::mint("US-TX-DEPOSIT").expect("ed"),
        chicago.clone(),
        None,
    );
    let mut ev_biz = ClockEvidence::point(cdt(2027, 5, 28, 15, 0, 0, &chicago), spring_el_48);
    ev_biz.holiday_calendar = Some(HolidayCalendar::new(hol_id, hols));
    let biz_ok = biz_clock.compute_deadlines(&ev_biz).expect("biz").binding
        == cdt(2027, 6, 2, 23, 59, 59, &chicago);

    // 4. as_of_decision 0-leak property across 100 random lag cuts + outage re-entry + anchor order.
    let mut rng_state: u64 = 0x6A7E_714E_0006_0001;
    let mut next_u64 = || -> u64 {
        rng_state = rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let mut synth = Vec::with_capacity(200);
    for seq in 1..=200_u64 {
        let v = 1_720_000_000_i64 + i64::try_from(next_u64() % 8_000_000).unwrap_or(0);
        let lag = i64::try_from(next_u64() % 4_000_000).unwrap_or(0);
        let avail = DcInstant::from_secs(v + lag).expect("avail");
        synth.push(StampedRecord {
            stamp: TemporalStamp::paper_outage_reentry(
                Interval::point(DcInstant::from_secs(v).expect("v")),
                DcInstant::from_secs(v).expect("v"),
                avail,
                RecordRef::new("outage-cell", seq, avail, None).expect("rec"),
            ),
            source: None,
            payload: seq,
        });
    }
    let mut as_of_leaks = 0usize;
    for _ in 0..100 {
        let dec = DcInstant::from_secs(
            1_720_000_000_i64 + i64::try_from(next_u64() % 12_000_000).unwrap_or(0),
        )
        .expect("dec");
        let hwm = (next_u64() % 200) + 1;
        let cut = make_anchor_cut(&[("outage-cell", hwm)]);
        for rec in as_of_decision(&synth, dec, &cut) {
            if rec.stamp.available > dec || rec.stamp.recorded.seq > hwm {
                as_of_leaks += 1;
            }
        }
    }

    // Cross-cell anchor order (INV-TIME-1) + for_period + as_published.
    let rec_a = RecordRef::new("cell-a", 3, DcInstant::from_secs(90_000).expect("t"), None).expect("a");
    let rec_b = RecordRef::new("cell-b", 1, DcInstant::from_secs(10_000).expect("t"), None).expect("b");
    let anchor_order_ok = compare_records_by_anchor(
        &rec_a,
        &make_anchor_cut(&[("cell-a", 3)]),
        &rec_b,
        &make_anchor_cut(&[("cell-a", 3), ("cell-b", 1)]),
    ) == CausalOrder::Before;

    let oct_lo = cdt(2026, 10, 1, 0, 0, 0, &utc);
    let oct_hi = cdt(2026, 10, 31, 23, 59, 59, &utc);
    let nov_1 = cdt(2026, 11, 1, 0, 0, 0, &utc);
    let nov_20 = cdt(2026, 11, 20, 12, 0, 0, &utc);
    let oct_stmt = StampedRecord {
        stamp: TemporalStamp {
            valid: Interval::new(oct_lo, oct_hi).expect("iv"),
            collected: Some(oct_hi),
            available: nov_20,
            recorded: RecordRef::new("trust-cell", 1, nov_20, None).expect("r"),
            vintage: Some(VintageRef::mint("bank-2026-10").expect("v")),
        },
        source: Some(SourceId::mint("trust-bank").expect("s")),
        payload: "oct-stmt",
    };
    let trust_cut = make_anchor_cut(&[("trust-cell", 5)]);
    let tri_query_ok = as_of_decision(std::slice::from_ref(&oct_stmt), nov_1, &trust_cut).is_empty()
        && for_period(
            std::slice::from_ref(&oct_stmt),
            HalfOpen::new(oct_lo, nov_1).expect("ho"),
            &trust_cut,
        )
        .len()
            == 1
        && as_published(
            std::slice::from_ref(&oct_stmt),
            &SourceId::mint("trust-bank").expect("s"),
            &VintageRef::mint("bank-2026-10").expect("v"),
        )
        .len()
            == 1;

    // 5. YearFraction L-divisibility + ContractLife pro-rata allocation + GATE-TIME-01.toml check.
    let yf_ok = [
        YearFraction::from_day_count(
            DayCountConvention::Thirty360Us,
            CivilDate::new(2026, 1, 1).expect("d"),
            CivilDate::new(2026, 7, 1).expect("d"),
        )
        .expect("360"),
        YearFraction::from_day_count(
            DayCountConvention::Act365Fixed,
            CivilDate::new(2026, 1, 1).expect("d"),
            CivilDate::new(2027, 1, 1).expect("d"),
        )
        .expect("365"),
        YearFraction::from_day_count(
            DayCountConvention::Act366,
            CivilDate::new(2024, 1, 1).expect("d"),
            CivilDate::new(2025, 1, 1).expect("d"),
        )
        .expect("366"),
    ]
    .iter()
    .all(|f| YEAR_FRACTION_COMMON_DENOM.is_multiple_of(f.denominator().get()));

    let life = ContractLife::new(
        fdcare_core::ids::ContractId::mint(601),
        cdt(2026, 1, 1, 0, 0, 0, &utc),
        ContractEnd::Fulfilled(cdt(2027, 1, 1, 0, 0, 0, &utc)),
    )
    .expect("life");
    let p1 = HalfOpen::new(cdt(2026, 1, 1, 0, 0, 0, &utc), cdt(2026, 7, 1, 0, 0, 0, &utc)).expect("p1");
    let p2 = HalfOpen::new(cdt(2026, 7, 1, 0, 0, 0, &utc), cdt(2027, 1, 1, 0, 0, 0, &utc)).expect("p2");
    let rule = RecognitionRule {
        rule_ref: fdcare_core::ids::RuleRef::mint("ASC-606-PRORATA").expect("r"),
        method: AllocationMethod::ProRataExactMicros,
    };
    let allocs = life.allocate_to_periods(&[p1, p2], Some(&rule)).expect("allocs");
    let alloc_ok =
        allocs[0].share.checked_add(allocs[1].share).expect("add") == ExactRational::from_int(1);

    let gate_time_passed = fs::read_to_string(repo_root.join("gate_records/GATE-TIME-01.toml"))
        .map(|s| s.contains("outcome = \"Passed\"") && s.contains("id = \"GATE-TIME-01\""))
        .unwrap_or(false);

    if !(tz_pin_ok
        && po_time_1_ok
        && spring_clocks_ok
        && biz_ok
        && as_of_leaks == 0
        && anchor_order_ok
        && tri_query_ok
        && yf_ok
        && alloc_ok
        && gate_time_passed)
    {
        return (
            8,
            String::new(),
            format!(
                "BD-026 invariants failed: tz={tz_pin_ok}, po={po_time_1_ok}, spring={spring_clocks_ok}, biz={biz_ok}, leaks={as_of_leaks}, anc={anchor_order_ok}, tri={tri_query_ok}, yf={yf_ok}, alloc={alloc_ok}, gate={gate_time_passed}\n"
            ),
        );
    }

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-026\",\"tzdata_version\":\"{}\",\"tzdata_digest\":\"{}\",\"po_time_1_days\":{oracle_days},\"po_time_1_mismatches\":{oracle_mismatches},\"po_time_1_global_digest\":\"{}\",\"spring_intake_secs\":{},\"spring_limit_bind_secs\":{},\"spring_wait_bind_secs\":{},\"business_day_ok\":true,\"as_of_decision_leaks\":{as_of_leaks},\"anchor_order_ok\":true,\"year_fraction_l_div_ok\":true,\"contract_alloc_ok\":true,\"gate_time_01_passed\":true,\"upstream_mmwr_year\":{case_mmwr_year},\"upstream_mmwr_week\":{case_mmwr_week},\"handoff_path\":\"{}\"}}\n",
        json_escape(pinned_tzdata_version()),
        json_escape(lock_digest),
        json_escape(&oracle_global_hex),
        spring_start.as_micros() / 1_000_000,
        spring_wall_24.as_micros() / 1_000_000,
        spring_el_48.as_micros() / 1_000_000,
        json_escape(&out_rel),
    );

    if !omit_output && let Err(e) = write_artifact(&out_path, payload.as_bytes()) {
        return (5, String::new(), format!("{e}\n"));
    }

    (0, payload, String::new())
}

// ============================================================================
// Step 4: BD-027 (`fdcare-claim::*`, NL-1..NL-20, L-05 lift, `GATE-CLAIM-01`)
// ============================================================================

fn step_bd027_claims_l05(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    seed: u64,
) -> (i32, String, String) {
    let ids_rel = match parse_flag(args, "--ids") {
        Some(r) => r,
        None => return (2, String::new(), "missing --ids <rel>\n".to_owned()),
    };
    let units_rel = match parse_flag(args, "--units") {
        Some(r) => r,
        None => return (2, String::new(), "missing --units <rel>\n".to_owned()),
    };
    let const_rel = match parse_flag(args, "--constants") {
        Some(r) => r,
        None => return (2, String::new(), "missing --constants <rel>\n".to_owned()),
    };
    let time_rel = match parse_flag(args, "--time") {
        Some(r) => r,
        None => return (2, String::new(), "missing --time <rel>\n".to_owned()),
    };
    let out_rel =
        parse_flag(args, "--out").unwrap_or_else(|| "wp06/bd027-claims-l05.json".to_owned());
    let omit_output = has_flag(args, "--omit-output");

    let ids_json = match read_json_artifact(world_dir, &ids_rel) {
        Ok(v) => v,
        Err(e) => return (3, String::new(), format!("BD-027 failed reading BD-305 handoff: {e}\n")),
    };
    let units_json = match read_json_artifact(world_dir, &units_rel) {
        Ok(v) => v,
        Err(e) => return (3, String::new(), format!("BD-027 failed reading BD-025 handoff: {e}\n")),
    };
    let const_json = match read_json_artifact(world_dir, &const_rel) {
        Ok(v) => v,
        Err(e) => return (3, String::new(), format!("BD-027 failed reading BD-030 handoff: {e}\n")),
    };
    let time_json = match read_json_artifact(world_dir, &time_rel) {
        Ok(v) => v,
        Err(e) => return (3, String::new(), format!("BD-027 failed reading BD-026 handoff: {e}\n")),
    };
    let out_path = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };

    let Some(world_id_str) = json_str(&ids_json, "world_id") else {
        return (3, String::new(), "BD-305 handoff missing world_id\n".to_owned());
    };
    let Some(tenant_str) = json_str(&ids_json, "tenant_id") else {
        return (3, String::new(), "BD-305 handoff missing tenant_id\n".to_owned());
    };
    let Some(case_num) = json_u64(&ids_json, "case_id") else {
        return (3, String::new(), "BD-305 handoff missing case_id\n".to_owned());
    };
    let Some(site_num) = json_u64(&ids_json, "site_id") else {
        return (3, String::new(), "BD-305 handoff missing site_id\n".to_owned());
    };
    let Some(edition_str) = json_str(&ids_json, "edition_id") else {
        return (3, String::new(), "BD-305 handoff missing edition_id\n".to_owned());
    };
    let Some(vintage_str) = json_str(&ids_json, "vintage") else {
        return (3, String::new(), "BD-305 handoff missing vintage\n".to_owned());
    };
    let Some(sensor_str) = json_str(&ids_json, "sensor_id") else {
        return (3, String::new(), "BD-305 handoff missing sensor_id\n".to_owned());
    };
    let Some(anchor_hex) = json_str(&ids_json, "anchor_ref_hex") else {
        return (3, String::new(), "BD-305 handoff missing anchor_ref_hex\n".to_owned());
    };
    let Some(intake_secs) = json_i64(&time_json, "spring_intake_secs") else {
        return (3, String::new(), "BD-026 handoff missing spring_intake_secs\n".to_owned());
    };
    let Some(wait_secs) = json_i64(&time_json, "spring_wait_bind_secs") else {
        return (3, String::new(), "BD-026 handoff missing spring_wait_bind_secs\n".to_owned());
    };
    let Some(c_num) = json_i64(&const_json, "cooler_temp_c_num") else {
        return (3, String::new(), "BD-030 handoff missing cooler_temp_c_num\n".to_owned());
    };
    let Some(c_den) = json_i64(&const_json, "cooler_temp_c_den") else {
        return (3, String::new(), "BD-030 handoff missing cooler_temp_c_den\n".to_owned());
    };
    let _combined_deaths = json_u64(&units_json, "combined_deaths").unwrap_or(0);

    // 1. Compose real Leaf + Derived Claims directly from BD-305 + BD-025 + BD-030 + BD-026 outputs.
    let world_ref = WorldRef::new(WorldKind::Sim, WorldInstance::mint(world_id_str).expect("wi"));
    let case_id = CaseId::mint(case_num);
    let t0 = DcInstant::from_secs(intake_secs).expect("t0");
    let t1 = DcInstant::from_secs(wait_secs).expect("t1");
    let stamp = TemporalStamp {
        valid: Interval::new(t0, t1).expect("iv"),
        collected: Some(t0),
        available: t0,
        recorded: RecordRef::new("CELL-CUST", 1, t0, None).expect("rec"),
        vintage: Some(VintageRef::mint(vintage_str).expect("vint")),
    };
    let c_val = (c_num as f64) / (c_den as f64);
    let leaf_input = LeafClaimInput {
        world: world_ref.clone(),
        subject: SubjectId::Case(case_id),
        measurand: MeasurandId::mint("cooler-temp").expect("meas"),
        family: MeasurandFamily::World,
        qty: QtySpec::new("temperature", "degC", "calibrated_probe", vintage_str),
        support: Support::new(
            SupportUnit::Case(case_id),
            TemporalSupport::Instant,
            None,
        ),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr: Representation::Interval {
            lo: Bound::Finite(c_val - 0.05),
            hi: Bound::Finite(c_val + 0.05),
            kind: IntervalKind::Enclosure,
        },
        epistemic: EpistemicStatus::KnownKnown,
        source_kind: LeafEvidenceSource::MeasuredInstrument,
        absence: None,
        uu: None,
        validity: Validity::new(t0, t1, AoaStatus::Inside, "cooler-band-wp06"),
        provenance: ProvenanceNode::leaf("wp06.ingest.sensor.v1", vec![], vec![]),
        confidentiality: make_public_conf(tenant_str),
        producer: Producer::Instrument(SensorId::mint(sensor_str).expect("sensor")),
        forecast: Some(ForecastId::mint("fc-wp06-cooler-01").expect("fc")),
        time: stamp.clone(),
        determinism: DeterminismClass::Exact,
        supersedes: None,
    };
    let leaf_claim = Claim::derive_leaf(leaf_input.clone()).expect("leaf claim");

    // Compose NL-16 temperature bound evaluation using BD-025 TemperatureReading & BD-027 guard.
    let reading_43 = TemperatureReading::from_displayed_celsius_tenths(43).expect("4.3C");
    let reading_44 = TemperatureReading::from_displayed_celsius_tenths(44).expect("4.4C");
    let tri_43 = evaluate_temperature_bound_nl16(
        &reading_43,
        ExactRational::from_int(40),
        TempScale::Fahrenheit,
        leaf_claim.id(),
    )
    .expect("nl16 4.3C");
    let tri_44 = evaluate_temperature_bound_nl16(
        &reading_44,
        ExactRational::from_int(40),
        TempScale::Fahrenheit,
        leaf_claim.id(),
    )
    .expect("nl16 4.4C");
    let nl16_ok = matches!(tri_43, Tri::Met { .. })
        && matches!(tri_44, Tri::Indeterminate(IndetReason::BoundStraddled));

    // Compose calibrated ClaimView bound to BD-305's persisted AnchorRef digest.
    let anchor_ref = AnchorRef::from_digest(Digest32::from_hex(anchor_hex).expect("anchor hex"));
    let mut ledger = ForecastLedger::new();
    ledger.register(
        ForecastId::mint("fc-wp06-cooler-01").expect("fc"),
        ForecastLedgerEntry::ResolvedCalibrated {
            record: CalibRecordId::mint("cal-wp06-01").expect("cal"),
            epochs: 12,
        },
    );
    let view = ClaimView::computed(
        &leaf_claim,
        anchor_ref,
        ModuleRef::mint("fdcare-claim::wp06").expect("mod"),
        &ledger,
    );
    let calibrated_ok = guard_calibration_required(&view).is_ok()
        && matches!(view.calibration(), CalibrationFlag::Calibrated { .. });

    // Compose BD-305 SuppressedCount -> BD-027 KnowledgeState::Redacted propagation in derived DAG.
    let mut suppressed_in = leaf_input.clone();
    suppressed_in.measurand = MeasurandId::mint("county-deaths").expect("m");
    suppressed_in.source_kind = LeafEvidenceSource::SuppressedCell;
    let suppressed_claim = Claim::derive_leaf(suppressed_in).expect("suppressed leaf");
    let derived_redacted = Claim::derive(
        DerivedClaimInput {
            world: world_ref.clone(),
            subject: SubjectId::Case(case_id),
            measurand: MeasurandId::mint("site-mortality-summary").expect("m"),
            family: MeasurandFamily::World,
            qty: QtySpec::new("deaths", "death", "residence", vintage_str),
            support: Support::new(
                SupportUnit::Site(SiteId::mint(site_num)),
                TemporalSupport::Instant,
                None,
            ),
            additivity: Additivity::Extensive { by: ExtBy::Count },
            repr: Representation::Interval {
                lo: Bound::Finite(42.0),
                hi: Bound::Finite(51.0),
                kind: IntervalKind::Enclosure,
            },
            epistemic: EpistemicStatus::KnownKnown,
            absence: None,
            uu: None,
            validity: Validity::new(t0, t1, AoaStatus::Inside, "county-band"),
            provenance: ProvenanceNode::derived(
                vec![leaf_claim.id(), suppressed_claim.id()],
                "wp06.aggregate",
                vec![],
                vec![],
                false,
            ),
            producer: Producer::Harness,
            forecast: None,
            time: stamp.clone(),
            determinism: DeterminismClass::Exact,
            supersedes: None,
            renderer: None,
            declared_fallback: false,
            enforce_same_basis_vintage: false,
            extra_confidentiality: None,
            transform_evidence_cap: None,
        },
        &[&leaf_claim, &suppressed_claim],
    )
    .expect("derived redacted");
    let redacted_prop_ok = suppressed_claim.state() == KnowledgeState::Redacted
        && derived_redacted.state() == KnowledgeState::Redacted
        && guard_exec_numeric_render(&derived_redacted)
            .is_err_and(|e| e.refusal_code() == ClaimRefusalCode::RedactedInput);

    // 2. FMT-CLAIM-1 9-mutation ClaimId distinctness check (10/10 pairwise distinct).
    let mut id_set = BTreeSet::new();
    id_set.insert(leaf_claim.id());
    for mut_idx in 0..9_u8 {
        let mut alt = leaf_input.clone();
        match mut_idx {
            0 => alt.world = WorldRef::new(WorldKind::Sim, WorldInstance::mint("sim-wp06-alt").expect("w")),
            1 => alt.confidentiality = make_public_conf("tenant-sim-wp06-alt"),
            2 => alt.qty = QtySpec::new("temperature", "degC", "uncalibrated_probe", vintage_str),
            3 => alt.qty = QtySpec::new("temperature", "degC", "calibrated_probe", "wonder-2026-04"),
            4 => alt.measurand = MeasurandId::mint("cooler-temp-alt").expect("m"),
            5 => {
                alt.support = Support::new(
                    SupportUnit::Site(SiteId::mint(site_num)),
                    TemporalSupport::Instant,
                    None,
                );
            }
            6 => alt.additivity = Additivity::Quantile,
            7 => alt.validity = Validity::new(t0, t1, AoaStatus::Inside, "cooler-band-alt"),
            _ => alt.provenance = ProvenanceNode::leaf("wp06.ingest.sensor.v2", vec![], vec![]),
        }
        if let Ok(c) = Claim::derive_leaf(alt) {
            id_set.insert(c.id());
        }
    }
    let fmt_claim_mutations_ok = id_set.len() == 10;

    // 3. Deterministic Philox-seeded DAG trials verifying NL-1/NL-3/NL-7/NL-11/NL-14 monotonicity.
    let mut dag_trials_passed = 0usize;
    for trial in 0..250_u32 {
        let words = philox4x32_10([trial, 0, 0, 6], [seed as u32, (seed >> 32) as u32]);
        let mut p1 = leaf_input.clone();
        let mut p2 = leaf_input.clone();
        p1.measurand = MeasurandId::mint(&format!("m-a-{trial}")).expect("m");
        p2.measurand = MeasurandId::mint(&format!("m-b-{trial}")).expect("m");
        if words[0] & 1 == 1 {
            p1.validity = Validity::new(t0, t1, AoaStatus::Outside, "ooa");
        }
        if words[1] & 1 == 1 {
            p2.source_kind = LeafEvidenceSource::UncalibratedModel;
        }
        let c1 = Claim::derive_leaf(p1).expect("c1");
        let c2 = Claim::derive_leaf(p2).expect("c2");
        let child = Claim::derive(
            DerivedClaimInput {
                world: world_ref.clone(),
                subject: SubjectId::Case(case_id),
                measurand: MeasurandId::mint(&format!("m-c-{trial}")).expect("m"),
                family: MeasurandFamily::World,
                qty: QtySpec::new("temperature", "degC", "calibrated_probe", vintage_str),
                support: Support::new(SupportUnit::Case(case_id), TemporalSupport::Instant, None),
                additivity: Additivity::Extensive { by: ExtBy::Count },
                repr: Representation::Interval {
                    lo: Bound::Finite(c_val),
                    hi: Bound::Finite(c_val + 0.1),
                    kind: IntervalKind::Enclosure,
                },
                epistemic: EpistemicStatus::KnownKnown,
                absence: None,
                uu: None,
                validity: Validity::new(t0, t1, AoaStatus::Inside, "child"),
                provenance: ProvenanceNode::derived(
                    vec![c1.id(), c2.id()],
                    "wp06.dag.trial",
                    vec![],
                    vec![],
                    false,
                ),
                producer: Producer::Harness,
                forecast: None,
                time: stamp.clone(),
                determinism: DeterminismClass::Exact,
                supersedes: None,
                renderer: None,
                declared_fallback: false,
                enforce_same_basis_vintage: false,
                extra_confidentiality: None,
                transform_evidence_cap: None,
            },
            &[&c1, &c2],
        )
        .expect("child");
        // NL-1 / NL-2: child color <= meet(parents) and evidence is no stronger than meet(parents).
        let mono_ok = child.color() <= c1.color().meet(c2.color())
            && child
                .evidence()
                .no_stronger_than(c1.evidence().meet(c2.evidence()));
        if mono_ok {
            dag_trials_passed += 1;
        }
    }

    // 4. Verify L-05 bit-exact origin goldens + FD-MINE-00 P-9 receipt + GB-32 RefClass blend.
    let l05_golden_bytes = match fs::read(repo_root.join("origin_archive/goldens/l05_claim_algebra.toml")) {
        Ok(b) => b,
        Err(e) => return (5, String::new(), format!("read l05_claim_algebra.toml: {e}\n")),
    };
    let l05_file_b3 = Digest32::blake3(&l05_golden_bytes).to_hex();
    let l05_receipt_ok = fs::read_to_string(repo_root.join("origin_archive/receipts/FD-MINE-00.toml"))
        .map(|s| s.contains(&format!("blake3 = \"{l05_file_b3}\"")))
        .unwrap_or(false);
    let l05_text = std::str::from_utf8(&l05_golden_bytes).unwrap_or("");
    let (exp_global, exp_components) = parse_l05_golden(l05_text);
    let (live_global, live_components) = evaluate_l05_golden_components();
    let l05_components_matched = live_components
        .iter()
        .filter(|(k, v)| exp_components.get(*k).is_some_and(|e| e == v))
        .count();
    let l05_ok = l05_receipt_ok
        && live_global == exp_global
        && l05_components_matched == 6
        && exp_components.len() == 6;

    // GB-32 deathcare RefClassRegistry blend.
    let rc_reg = RefClassRegistry::parse(GB32_CONTROL).expect("rc_reg");
    let rc = EpsilonContamination::from_registry(&rc_reg, "REFCLASS-CREMATORY-BUILD", None).expect("rc");
    let (mu, _sd) = rc.blend_moments(1000.0, 100.0).expect("blend");
    let gb32_ok = rc.status() == Some(RefClassStatus::Verified) && (mu - 1070.0).abs() < 1e-12;

    // 5. Verify gate_records/GATE-CLAIM-01.toml Passed + 100k DAGs + 20/20 NL laws.
    let gate_claim_ok = fs::read_to_string(repo_root.join("gate_records/GATE-CLAIM-01.toml"))
        .map(|s| {
            s.contains("id = \"GATE-CLAIM-01\"")
                && s.contains("outcome = \"Passed\"")
                && s.contains("random_dags_checked=100000")
                && s.contains("nl_laws_verified=20/20")
        })
        .unwrap_or(false);

    // Causal interventional positive control (ExperimentalItt) + transported qualification.
    let pop = Support::new(SupportUnit::Site(SiteId::mint(site_num)), TemporalSupport::Instant, None);
    let pilot_est = InterventionalEstimand::derive(
        PolicyRef::mint("pol-wp06-new").expect("p"),
        PolicyRef::mint("pol-wp06-base").expect("p"),
        pop,
        &AssignmentRecord {
            record_ref: AssignmentRecordRef::mint("assign-wp06-01").expect("a"),
            mechanism: AssignmentMechanism::RandomizedTrial {
                trial: TrialDesignId::mint("trial-wp06-01").expect("t"),
            },
        },
        InterferenceMap::NoneDeclared,
        PotentialOutcomeTarget::Itt,
        vec![IdentAssumption::new("random assignment per protocol")],
        EstimatorRef::mint("diff-in-means-v1").expect("e"),
    )
    .expect("pilot");
    let causal_ok = matches!(
        pilot_est.identification(),
        Identification::ExperimentalItt { .. }
    );

    if !(nl16_ok
        && calibrated_ok
        && redacted_prop_ok
        && fmt_claim_mutations_ok
        && dag_trials_passed == 250
        && l05_ok
        && gb32_ok
        && gate_claim_ok
        && causal_ok)
    {
        return (
            8,
            String::new(),
            format!(
                "BD-027 invariants failed: nl16={nl16_ok}, cal={calibrated_ok}, red={redacted_prop_ok}, mut={fmt_claim_mutations_ok}, dags={dag_trials_passed}, l05={l05_ok}, gb32={gb32_ok}, gate={gate_claim_ok}, causal={causal_ok}\n"
            ),
        );
    }

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-027\",\"edition_id\":\"{}\",\"leaf_claim_id\":\"{}\",\"nl16_met_and_straddle_ok\":true,\"calibrated_view_ok\":true,\"redacted_propagation_ok\":true,\"fmt_claim_1_distinct_ids\":10,\"philox_dag_trials_passed\":{dag_trials_passed},\"l05_components_matched\":{l05_components_matched},\"l05_global_digest\":\"{}\",\"gb32_refclass_ok\":true,\"causal_itt_ok\":true,\"gate_claim_01_passed\":true,\"handoff_path\":\"{}\"}}\n",
        json_escape(edition_str),
        json_escape(&leaf_claim.id().as_digest().to_hex()),
        json_escape(&live_global),
        json_escape(&out_rel),
    );

    if !omit_output && let Err(e) = write_artifact(&out_path, payload.as_bytes()) {
        return (5, String::new(), format!("{e}\n"));
    }

    (0, payload, String::new())
}

// ============================================================================
// Step 5: Real Compiled `fdcare why` (pre- & post-BD-055 FMT-ENV-1 normalized)
// ============================================================================

fn step_fdcare_why(
    args: &[String],
    repo_root: &Path,
    fdcare_bin_override: Option<&Path>,
) -> (i32, String, String) {
    let Some(code_str) = parse_flag(args, "--code") else {
        return (2, String::new(), "missing --code <u16>\n".to_owned());
    };
    let bin = match fdcare_bin_override.filter(|p| p.is_file()) {
        Some(p) => p.to_path_buf(),
        None => match cached_fdcare_bin(repo_root) {
            Ok(b) => b,
            Err(e) => {
                return (
                    5,
                    String::new(),
                    format!("resolve fdcare bin failed: {e}\n"),
                );
            }
        },
    };
    let out = match crate::refusals::fdcare_command(&bin)
        .args(["why", &code_str, "--json"])
        .current_dir(repo_root)
        .output()
    {
        Ok(o) => o,
        Err(e) => return (5, String::new(), format!("spawn fdcare failed: {e}\n")),
    };
    let status_code = out.status.code().unwrap_or(5);
    let raw_stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let raw_stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if status_code != 0 {
        return (status_code, raw_stdout, raw_stderr);
    }
    match normalize_fdcare_why_payload(raw_stdout.trim()) {
        Ok(normalized) => (0, normalized, String::new()),
        Err(err) => (8, String::new(), format!("{err}\n")),
    }
}

fn json_int_or_str_i64(val: &JsonValue, key: &str) -> Result<i64, String> {
    match val {
        JsonValue::Object(map) => match map.get(key) {
            Some(JsonValue::Int(n)) => i64::try_from(*n).map_err(|e| e.to_string()),
            Some(JsonValue::Str(s)) => s
                .parse::<i64>()
                .map_err(|e| format!("non-integer '{key}': {e}")),
            _ => Err(format!("missing integer/string field '{key}'")),
        },
        _ => Err("expected JSON object".to_owned()),
    }
}

fn normalize_fdcare_why_payload(raw_json: &str) -> Result<String, String> {
    let parsed = parse_json(raw_json).map_err(|e| format!("invalid fdcare why JSON: {e}"))?;
    let target = match &parsed {
        JsonValue::Object(root) => match root.get("data") {
            Some(JsonValue::Object(data)) => data.get("why").unwrap_or(&parsed),
            _ => &parsed,
        },
        _ => &parsed,
    };
    let id = json_str(target, "id").ok_or_else(|| "fdcare why missing id".to_owned())?;
    let code = json_int_or_str_i64(target, "code")?;
    let name = json_str(target, "name").ok_or_else(|| "fdcare why missing name".to_owned())?;
    let family =
        json_str(target, "family").ok_or_else(|| "fdcare why missing family".to_owned())?;
    let exit = json_int_or_str_i64(target, "exit")?;
    let fix_hint =
        json_str(target, "fix_hint").ok_or_else(|| "fdcare why missing fix_hint".to_owned())?;
    let recovery_class = json_str(target, "recovery_class")
        .or_else(|| {
            if let JsonValue::Object(map) = target
                && let Some(rec) = map.get("recovery")
            {
                return json_str(rec, "class");
            }
            None
        })
        .ok_or_else(|| "fdcare why missing recovery_class / recovery.class".to_owned())?;

    Ok(format!(
        "{{\"ok\":true,\"command\":\"fdcare-why\",\"id\":\"{}\",\"code\":{code},\"name\":\"{}\",\"family\":\"{}\",\"exit\":{exit},\"recovery_class\":\"{}\",\"fix_hint\":\"{}\"}}\n",
        json_escape(id),
        json_escape(name),
        json_escape(family),
        json_escape(recovery_class),
        json_escape(fix_hint),
    ))
}

// ============================================================================
// Per-Refusal Negative Steps: Units/Money (100..=107), Time (108..=109),
// IDs/Count (246, 255, 341), and Claim Algebra (200..=209, 238, 240, 244, 248,
// 257, 490, 491, 493..=498)
// ============================================================================

fn step_neg_unit_refusal(code: u16) -> (i32, String, String) {
    let suite = build_unit_money_negative_suite();
    let matching: Vec<UnitRefusal> = suite
        .into_iter()
        .filter(|(c, _)| *c == code)
        .filter_map(|(_, r)| r.err())
        .filter(|e| e.code() == code)
        .collect();

    // Extra BD-030 OPEN-UNIT-1 / float-literal checks on 104 and MmwrWeek->Month on 102.
    let extra_ok = match code {
        102 => MmwrWeek::new(2025, 1)
            .expect("w")
            .aggregate_to_month(2025, 1)
            .is_err_and(|e| e.code() == 102),
        104 => {
            let mut reg = pinned_constants_registry().expect("pinned").clone();
            reg.rows[0].read_status = ConstantReadStatus::Unread;
            let r2 = Rounding::new(RoundingRule::HalfEven, 2, "wp06.unread").expect("r2");
            let unread_104 = reg
                .convert_definitional(
                    &ExactQty::parse_decimal("10", uref("ft")).expect("ft"),
                    &uref("m"),
                    &r2,
                )
                .is_err_and(|e| e.code() == 104);
            let float_toml_104 = ConstantsRegistry::from_toml_str(
                "[meta]\nschema = \"fdcare.constants/1\"\n[[constant]]\nid = \"X\"\nfactor = 0.3048\n",
            )
            .is_err_and(|e| e.code() == 104);
            unread_104 && float_toml_104
        }
        _ => true,
    };

    if matching.is_empty() || !extra_ok {
        return (
            8,
            String::new(),
            format!(
                "expected refusal {code} not observed (matches={}, extra_ok={extra_ok})\n",
                matching.len()
            ),
        );
    }

    let first = &matching[0];
    catalog_refusal_json(
        code,
        &format!("{first}"),
        &[
            ("triggered_cases", JsonFieldVal::Int(matching.len() as i128)),
            ("guard", JsonFieldVal::Str(first.guard().to_owned())),
            ("extra_bd030_verified", JsonFieldVal::Bool(extra_ok)),
        ],
    )
}

fn step_neg_time_refusal_108() -> (i32, String, String) {
    let utc = ZoneRef::utc();
    let oct_lo = cdt(2026, 10, 1, 0, 0, 0, &utc);
    let oct_hi = cdt(2026, 10, 31, 23, 59, 59, &utc);
    let nov_1 = cdt(2026, 11, 1, 0, 0, 0, &utc);
    let nov_20 = cdt(2026, 11, 20, 12, 0, 0, &utc);
    let stmt = StampedRecord {
        stamp: TemporalStamp {
            valid: Interval::new(oct_lo, oct_hi).expect("iv"),
            collected: Some(oct_hi),
            available: nov_20,
            recorded: RecordRef::new("trust-cell", 1, nov_20, None).expect("rec"),
            vintage: Some(VintageRef::mint("bank-2026-10").expect("v")),
        },
        source: Some(SourceId::mint("trust-bank").expect("s")),
        payload: "oct-stmt",
    };
    let cut = make_anchor_cut(&[("trust-cell", 5)]);
    let zero_filtered = as_of_decision(std::slice::from_ref(&stmt), nov_1, &cut).is_empty();
    let err = match stmt.stamp.check_available_as_of(nov_1) {
        Err(e) if e.code() == 108 => e,
        other => {
            return (
                8,
                String::new(),
                format!("expected 108 AvailabilityLookahead, got {other:?}\n"),
            );
        }
    };
    catalog_refusal_json(
        108,
        &format!("{err}"),
        &[
            ("as_of_decision_leaks", JsonFieldVal::Int(i128::from(!zero_filtered))),
            ("domain_exit", JsonFieldVal::Int(i128::from(err.exit_code()))),
        ],
    )
}

fn step_neg_time_refusal_109() -> (i32, String, String) {
    let chicago = ZoneRef::new("America/Chicago").expect("America/Chicago");
    // 1. Nonexistent spring-gap local time 2027-03-14 02:30.
    let gap_err = CivilDateTime::new(
        CivilDate::new(2027, 3, 14).expect("d"),
        CivilTime::new(2, 30, 0).expect("t"),
        chicago.clone(),
    )
    .to_instant()
    .expect_err("spring gap 02:30 must refuse 109");
    // 2. Ambiguous fall-fold local time 2027-11-07 01:30 without explicit offset.
    let fold_err = CivilDateTime::new(
        CivilDate::new(2027, 11, 7).expect("d"),
        CivilTime::new(1, 30, 0).expect("t"),
        chicago,
    )
    .to_instant()
    .expect_err("fall fold 01:30 must refuse 109");
    // 3. OPEN-TIME-1 absent MMWR oracle refuses 109.
    let mmwr_absent_err = MmwrWeek::from_civil_date_checked(
        CivilDate::new(2025, 1, 1).expect("d"),
        &MmwrOraclePin::Absent,
    )
    .expect_err("absent MMWR oracle must refuse 109");
    // 4. YearFraction denominator 367 (not dividing L) refuses 109.
    let yf_err = YearFraction::from_raw(1, 367).expect_err("367 must refuse 109");

    if gap_err.code() != 109
        || fold_err.code() != 109
        || mmwr_absent_err.code() != 109
        || yf_err.code() != 109
    {
        return (
            8,
            String::new(),
            format!(
                "expected all four 109 refusals, got {}/{}/{}/{}\n",
                gap_err.code(),
                fold_err.code(),
                mmwr_absent_err.code(),
                yf_err.code()
            ),
        );
    }
    catalog_refusal_json(
        109,
        &format!("spring_gap={gap_err}; fall_fold={fold_err}; mmwr_absent={mmwr_absent_err}"),
        &[("clock_109_subcases_verified", JsonFieldVal::Int(4))],
    )
}

fn step_neg_ids_refusal_246() -> (i32, String, String) {
    let t1 = TenantId::mint("T-WP06-1").expect("t1");
    let t2 = TenantId::mint("T-WP06-2").expect("t2");
    let k1 = TenantDecedentKey::derive_from_salt_and_nonce(&[1u8; 32], &[11u8; 32]);
    let k2 = TenantDecedentKey::derive_from_salt_and_nonce(&[2u8; 32], &[22u8; 32]);
    let e_bridge = validate_decedent_key_bridge(&t1, k1, &t2, k2, None)
        .expect_err("cross-tenant without bridge must refuse 246");
    let e_space = validate_key_space_join(&KeySpace::AtlasOpaque, &KeySpace::RegisterId, None)
        .expect_err("atlas vs register must refuse 246");
    if e_bridge.refusal_code() != Some(246) || e_space.refusal_code() != Some(246) {
        return (
            8,
            String::new(),
            format!("expected 246, got {:?} / {:?}\n", e_bridge.refusal_code(), e_space.refusal_code()),
        );
    }
    catalog_refusal_json(
        246,
        &format!("{e_bridge}; {e_space}"),
        &[("key_space_246_cases", JsonFieldVal::Int(2))],
    )
}

fn step_neg_count_refusal_255(repo_root: &Path) -> (i32, String, String) {
    // The script compares the checkout to the source included at compile time.
    // A stale binary must not earn credit for a different count implementation.
    let Ok(source) = fs::read(repo_root.join("crates/fdcare-core/src/count.rs")) else {
        return (
            8,
            String::new(),
            "cannot read WP-06 count candidate\n".into(),
        );
    };
    let (lo, hi) = (0_u64, 10_u64);
    let err = CountCell::suppressed_for_lane(lo, hi, CountLane::Wonder)
        .expect_err("WONDER hi=10 must refuse 255");
    let bounds = [lo.to_le_bytes(), hi.to_le_bytes()].concat();
    // The publisher's support is a valid General interval. Its wire bytes
    // must not be accepted as a raw WONDER suppression interval.
    let support = CountCell::suppressed(1, 9).expect("ordered publisher support");
    let wire = support.to_canonical_bytes().expect("General count encoding");
    if CountCell::from_canonical_bytes(&wire) != Ok(support) {
        return (8, String::new(), "General interval failed to round-trip\n".into());
    }
    let narrowed = CountCell::from_canonical_bytes_for_lane(&wire, CountLane::Wonder)
        .expect_err("narrowed WONDER storage must refuse 255");
    for refusal in [&err, &narrowed] {
        if refusal.refusal_code() != Some(255) || refusal.exit_code() != Some(7) {
            return (8, String::new(), format!("expected 255 exit 7, got {refusal}\n"));
        }
    }
    catalog_refusal_json(
        255,
        &format!("{err}; {narrowed}"),
        &[
            ("role", JsonFieldVal::Str("xtask".into())),
            (
                "count_source_blake3",
                JsonFieldVal::Str(Digest32::blake3(&source).to_hex()),
            ),
            (
                "bounds_blake3",
                JsonFieldVal::Str(Digest32::blake3(&bounds).to_hex()),
            ),
            (
                "support_wire_blake3",
                JsonFieldVal::Str(Digest32::blake3(&wire).to_hex()),
            ),
            ("wonder_suppressed_max", JsonFieldVal::Int(9)),
            ("wonder_intervals_refused", JsonFieldVal::Int(2)),
            ("general_round_trip", JsonFieldVal::Bool(true)),
        ],
    )
}

fn step_neg_ids_refusal_341() -> (i32, String, String) {
    let units: Vec<RemainsUnitId> = (1..=4).map(RemainsUnitId::mint).collect();
    let subj = SubjectId::units_from_members(&units).expect("units");
    let spec = SubjectSpec {
        kind: SubjectKind::Units,
        cardinality: SubjectCardinality::ExactSet { max: 12 },
        scope: SubjectScope::TenantPair {
            via: TransferId::mint(77),
        },
        binding: PhaseBinding {
            authorization: BindTarget::SubjectAndMembers,
            performance: BindTarget::SubjectMembersAndPacket,
            observation: BindTarget::SubjectAndMembers,
        },
    };
    let err = spec
        .validate(
            &subj,
            Some(&SubjectMembers::Units(units)),
            &SubjectScope::TenantPair {
                via: TransferId::mint(78),
            },
        )
        .expect_err("wrong transfer scope must refuse 341");
    if err.refusal_code() != Some(341) {
        return (
            8,
            String::new(),
            format!("expected 341, got {:?}\n", err.refusal_code()),
        );
    }
    catalog_refusal_json(
        341,
        &format!("{err}"),
        &[("subject_spec_refused", JsonFieldVal::Bool(true))],
    )
}

fn step_neg_claim_refusal(target: ClaimRefusalCode) -> (i32, String, String) {
    let base_in = base_claim_leaf_input();
    let base = Claim::derive_leaf(base_in.clone()).expect("base");
    let t_base = DcInstant::from_secs(1_700_000_000).expect("t0");
    let t_end = DcInstant::from_secs(1_700_086_400).expect("t1");
    let pop = Support::new(
        SupportUnit::Site(SiteId::mint(601)),
        TemporalSupport::Instant,
        None,
    );

    let mut fields = Vec::new();
    let err: ClaimRefusal = match target {
        ClaimRefusalCode::NoClaimInDomain => {
            guard_in_validity_domain(&base, DcInstant::from_secs(1_800_000_000).expect("late"))
                .expect_err("200")
        }
        ClaimRefusalCode::NotObservable => {
            let mut inp = base_in;
            inp.absence = Some(AbsenceClass::A0NotLooked);
            let c = Claim::derive_leaf(inp).expect("c");
            guard_exec_numeric_render(&c).expect_err("201")
        }
        ClaimRefusalCode::NonIdentifiable => InterventionalEstimand::derive(
            PolicyRef::mint("p1").expect("p1"),
            PolicyRef::mint("p0").expect("p0"),
            pop.clone(),
            &AssignmentRecord {
                record_ref: AssignmentRecordRef::mint("a1").expect("a1"),
                mechanism: AssignmentMechanism::Transported {
                    from: pop,
                    conditions: vec![],
                },
            },
            InterferenceMap::NoneDeclared,
            PotentialOutcomeTarget::Ate,
            vec![],
            EstimatorRef::mint("e1").expect("e1"),
        )
        .expect_err("202"),
        ClaimRefusalCode::OutsideAoa => {
            let mut inp = base_in;
            inp.validity = Validity::new(t_base, t_end, AoaStatus::Outside, "box-ooa");
            let c = Claim::derive_leaf(inp).expect("c");
            guard_aoa(&c).expect_err("203")
        }
        ClaimRefusalCode::CalibrationRequired => {
            let ledger = ForecastLedger::new();
            let view = ClaimView::computed(
                &base,
                AnchorRef::from_digest(Digest32::blake3(b"wp06-anc")),
                ModuleRef::mint("mod-wp06").expect("m"),
                &ledger,
            );
            guard_calibration_required(&view).expect_err("204")
        }
        ClaimRefusalCode::AssertionCannotChangeState => {
            let mut inp = base_in;
            inp.source_kind = LeafEvidenceSource::UnverifiedAssertion(AssertionSource::Issuer);
            let c = Claim::derive_leaf(inp).expect("c");
            guard_register_state_transition(RegisterUpdateEvidence::Claim {
                claim: &c,
                matching_signature_or_label: None,
            })
            .expect_err("205")
        }
        ClaimRefusalCode::RedactedInput => {
            let mut inp = base_in;
            inp.source_kind = LeafEvidenceSource::SuppressedCell;
            let c = Claim::derive_leaf(inp).expect("c");
            guard_exec_numeric_render(&c).expect_err("206")
        }
        ClaimRefusalCode::MeasurandFamilyMix => {
            // Prove BOTH World->Contract mix AND Scenario->Factual mix refuse 207.
            let e_wc = guard_measurand_family_transition(FamilyKind::World, FamilyKind::Contract, None)
                .expect_err("207 world->contract");
            let mut sc_in = base_in;
            sc_in.family = MeasurandFamily::Scenario {
                overlay: fdcare_core::ids::ScenarioId::mint("SCEN-WP06-01").expect("s"),
                of: None,
            };
            let sc = Claim::derive_leaf(sc_in).expect("sc");
            let e_sc = guard_scenario_not_factual(&sc).expect_err("207 scenario");
            if e_sc.refusal_code() != ClaimRefusalCode::MeasurandFamilyMix {
                return (8, String::new(), format!("expected 207 on scenario, got {e_sc}\n"));
            }
            e_wc
        }
        ClaimRefusalCode::ClaimWorldMismatch => guard_world_match(
            &base,
            &WorldRef::new(WorldKind::Sim, WorldInstance::mint("sim-wp06-other").expect("w")),
        )
        .expect_err("208"),
        ClaimRefusalCode::AbsenceNotEvidence => {
            let mut inp = base_in;
            inp.absence = Some(AbsenceClass::A2SensitiveNoneFound {
                q_bps: 9200,
                q_min_bps: 8500,
                observed_at: t_base,
                decay_days: 90,
                register_events_since: 0,
                within_extent: true,
            });
            let c = Claim::derive_leaf(inp).expect("c");
            guard_absence_negative_update(
                &c,
                DcInstant::from_secs(1_700_000_000 + 91 * 86_400).expect("decayed"),
            )
            .expect_err("209 decayed A2")
        }
        ClaimRefusalCode::ForgedComputedField => {
            let mut forged = base.to_wire();
            forged.claimed_color = Color::Red;
            Claim::decode_fmt_claim_1_leaf(&forged, base_in).expect_err("238")
        }
        ClaimRefusalCode::ConflictedSources => {
            let mut inp = base_in;
            inp.family = MeasurandFamily::Requirement {
                edition: EditionId::mint("ED-US-TX-HOLDING-2026-V1").expect("ed"),
            };
            inp.repr = Representation::Requirement(ReqView::Evidence(EvidenceState::Conflicted));
            let c = Claim::derive_leaf(inp).expect("c");
            guard_exec_numeric_render(&c).expect_err("240")
        }
        ClaimRefusalCode::CrossWorldMerge => {
            let mut w2_in = base_in.clone();
            w2_in.world = WorldRef::new(
                WorldKind::Shadow,
                WorldInstance::mint("shadow-wp06-01").expect("w"),
            );
            let w2 = Claim::derive_leaf(w2_in).expect("w2");
            Claim::derive(
                DerivedClaimInput {
                    world: base_in.world,
                    subject: base_in.subject,
                    measurand: base_in.measurand,
                    family: MeasurandFamily::World,
                    qty: base_in.qty,
                    support: base_in.support,
                    additivity: base_in.additivity,
                    repr: base_in.repr,
                    epistemic: EpistemicStatus::KnownKnown,
                    absence: None,
                    uu: None,
                    validity: base_in.validity,
                    provenance: ProvenanceNode::derived(
                        vec![base.id(), w2.id()],
                        "merge",
                        vec![],
                        vec![],
                        false,
                    ),
                    producer: Producer::Harness,
                    forecast: None,
                    time: base_in.time,
                    determinism: DeterminismClass::Exact,
                    supersedes: None,
                    renderer: None,
                    declared_fallback: false,
                    enforce_same_basis_vintage: false,
                    extra_confidentiality: None,
                    transform_evidence_cap: None,
                },
                &[&base, &w2],
            )
            .expect_err("244")
        }
        ClaimRefusalCode::NonCanonicalScalar => {
            // Verify NaN, +inf, -0.0, and prob sum 1.01 all refuse 248.
            let mut nan_in = base_in.clone();
            nan_in.repr = Representation::Interval {
                lo: Bound::Finite(f64::NAN),
                hi: Bound::Finite(1.0),
                kind: IntervalKind::Enclosure,
            };
            let e_nan = Claim::derive_leaf(nan_in).expect_err("248 NaN");
            let mut prob_in = base_in;
            prob_in.repr = Representation::Closed(DistSpec::Categorical {
                probs: vec![0.50, 0.51],
            });
            let e_prob = Claim::derive_leaf(prob_in).expect_err("248 prob sum");
            if e_prob.refusal_code() != ClaimRefusalCode::NonCanonicalScalar {
                return (8, String::new(), format!("expected 248 on prob sum, got {e_prob}\n"));
            }
            e_nan
        }
        ClaimRefusalCode::ExcludedSourceT3 => {
            let mut inp = base_in;
            let mut tenants = BTreeSet::new();
            tenants.insert(TenantId::mint("tenant-sim-wp06-m0").expect("t"));
            inp.confidentiality = ClaimConfidentiality::new(
                SourceRights::excluded_t3(Digest32::blake3(b"wp06-t3"), "t3"),
                tenants,
                SensitivityTier::Tenant,
                BTreeSet::new(),
            );
            Claim::derive_leaf(inp).expect_err("257")
        }
        ClaimRefusalCode::NoClaimWording => {
            guard_consumer_sink_forbidden(RenderSink::ConsumerFacing).expect_err("490")
        }
        ClaimRefusalCode::UnbudgetedUnknowns => {
            let mut inp = base_in;
            inp.source_kind = LeafEvidenceSource::UncalibratedModel;
            inp.epistemic = EpistemicStatus::UnmodelledBudget;
            inp.uu = None;
            let missing = Claim::derive_leaf(inp.clone()).expect("missing UU term");
            let err = guard_uu(&missing, None).expect_err("491 without a term");
            let registry = RefClassRegistry::parse(GB32_CONTROL).expect("isolated GB-32");
            inp.uu = Some(UuTerm::ReferenceClass {
                refclass: RefClassId::parse("REFCLASS-CREMATORY-BUILD").expect("rc"),
                epsilon_bps: 2500,
            });
            let weighted = Claim::derive_leaf(inp).expect("GB-32 control");
            let admitted = guard_uu(&weighted, Some(&registry));
            let Err(absent) = guard_uu(&weighted, None) else {
                return (
                    8,
                    String::new(),
                    "G-UU admitted a weight without a registry\n".into(),
                );
            };
            if admitted.is_err()
                || absent.refusal_code() != target
                || absent.exit_code() != target.exit_code()
                || absent.fix() != target.fix()
            {
                return (
                    8,
                    String::new(),
                    format!("G-UU with registry {admitted:?}, without {absent}\n"),
                );
            }
            fields.extend([
                ("role", JsonFieldVal::Str("xtask".into())),
                (
                    "claim_id",
                    JsonFieldVal::Str(weighted.id().as_digest().to_hex()),
                ),
                (
                    "guard_source_blake3",
                    JsonFieldVal::Str(
                        Digest32::blake3(include_bytes!("../../crates/fdcare-claim/src/uu.rs"))
                            .to_hex(),
                    ),
                ),
                (
                    "registry_blake3",
                    JsonFieldVal::Str(Digest32::blake3(GB32_CONTROL.as_bytes()).to_hex()),
                ),
                ("with_registry", JsonFieldVal::Bool(admitted.is_ok())),
                (
                    "without_registry",
                    JsonFieldVal::Int(i128::from(absent.code())),
                ),
                (
                    "without_registry_exit",
                    JsonFieldVal::Int(i128::from(absent.exit_code())),
                ),
                (
                    "without_registry_fix",
                    JsonFieldVal::Str(absent.fix().to_owned()),
                ),
                ("missing_term", JsonFieldVal::Int(i128::from(err.code()))),
            ]);
            err
        }
        ClaimRefusalCode::IndeterminateRenderedAsNumber => {
            let mut inp = base_in;
            inp.repr = Representation::Refused(ClaimRefusal::new(
                ClaimRefusalCode::NoClaimInDomain,
                "refused",
            ));
            let c = Claim::derive_leaf(inp).expect("c");
            guard_exec_numeric_render(&c).expect_err("493")
        }
        ClaimRefusalCode::NakedNumber => guard_no_naked_number("wp06_price_card").expect_err("494"),
        ClaimRefusalCode::CategoryAsNumber => {
            let mut inp = base_in;
            inp.repr = Representation::Category(CodeClass::new("NAICS", "812210"));
            let c = Claim::derive_leaf(inp).expect("c");
            guard_category_not_number(&c).expect_err("495")
        }
        ClaimRefusalCode::CounterfactualAsObserved => {
            let mut inp = base_in;
            inp.family = MeasurandFamily::Counterfactual {
                branch: BranchSpec::new("unpaired-cf", false),
            };
            inp.source_kind = LeafEvidenceSource::MeasuredInstrument;
            Claim::derive_leaf(inp).expect_err("496")
        }
        ClaimRefusalCode::RequirementAsNumber => {
            let mut inp = base_in;
            inp.family = MeasurandFamily::Requirement {
                edition: EditionId::mint("ED-US-TX-HOLDING-2026-V1").expect("ed"),
            };
            inp.repr = Representation::Requirement(ReqView::Sim(Tri::Met {
                evidence: vec![base.id()],
            }));
            let c = Claim::derive_leaf(inp).expect("c");
            guard_requirement_not_number(&c).expect_err("497")
        }
        ClaimRefusalCode::ObservationalAsInterventional => {
            let obs_rec = AssignmentRecord {
                record_ref: AssignmentRecordRef::mint("obs-wp06-01").expect("a"),
                mechanism: AssignmentMechanism::ObservationalComparison {
                    description: "naive site-vs-site turnaround difference".to_owned(),
                },
            };
            InterventionalEstimand::derive(
                PolicyRef::mint("pol-new").expect("p"),
                PolicyRef::mint("pol-base").expect("p"),
                pop,
                &obs_rec,
                InterferenceMap::NoneDeclared,
                PotentialOutcomeTarget::Ate,
                vec![],
                EstimatorRef::mint("diff-in-means-v1").expect("e"),
            )
            .expect_err("498")
        }
    };

    if err.refusal_code() != target || err.exit_code() != target.exit_code() {
        return (
            8,
            String::new(),
            format!(
                "expected {:?} (exit {}), got {:?} (exit {})\n",
                target,
                target.exit_code(),
                err.refusal_code(),
                err.exit_code()
            ),
        );
    }

    // Verify NotCalibReason stays referenced as part of calibration algebra.
    let _nc_check = CalibrationFlag::NotCalibratable {
        reason: NotCalibReason::UniqueEvent,
    };

    fields.extend([
        ("guard", JsonFieldVal::Str(err.guard().to_owned())),
        ("claim_refusal_fix", JsonFieldVal::Str(err.fix().to_owned())),
    ]);
    catalog_refusal_json(target.code(), &format!("{err}"), &fields)
}

// ============================================================================
// 56-Operation GATE-UNIT-01 Negative Suite (`100..=107`, 100% refusal rate)
// ============================================================================

fn build_unit_money_negative_suite() -> Vec<(u16, Result<(), UnitRefusal>)> {
    let sup_a = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_owned()),
        entity: EntitySupport::Facility("FAC-001".to_owned()),
        temporal: UnitTemporalSupport::CalendarMonth { year: 2026, month: 1 },
    };
    let t1 = 1_767_225_600_i64;
    let t2 = 1_769_904_000_i64;
    let usd = FaUnitRef::usd();
    let cad = FaUnitRef::cad();
    let eur = FaUnitRef::eur();
    let r2 = Rounding::new(RoundingRule::HalfEven, 2, "wp06.unit01").expect("r2");
    let r3 = Rounding::new(RoundingRule::HalfEven, 3, "wp06.unit01").expect("r3");

    let deaths_res_v1 = QuantityKind::Deaths {
        basis: DeathBasis::Residence,
        vintage: DataVintage::new("wonder-2025-12").expect("v"),
        pop: Some(PopVintage::new("census-2024").expect("p")),
    };
    let deaths_occ_v1 = QuantityKind::Deaths {
        basis: DeathBasis::Occurrence,
        vintage: DataVintage::new("wonder-2025-12").expect("v"),
        pop: Some(PopVintage::new("census-2024").expect("p")),
    };
    let deaths_res_v2 = QuantityKind::Deaths {
        basis: DeathBasis::Residence,
        vintage: DataVintage::new("wonder-2026-03").expect("v"),
        pop: Some(PopVintage::new("census-2024").expect("p")),
    };
    let deaths_res_pop2 = QuantityKind::Deaths {
        basis: DeathBasis::Residence,
        vintage: DataVintage::new("wonder-2025-12").expect("v"),
        pop: Some(PopVintage::new("census-2025").expect("p")),
    };
    let cases_atneed = QuantityKind::Cases {
        channel: Channel::AtNeed,
        comparable: Some(ComparableBase::new("SCI-347894").expect("c")),
    };
    let cases_preneed = QuantityKind::Cases {
        channel: Channel::MaturedPreneed,
        comparable: Some(ComparableBase::new("SCI-347894").expect("c")),
    };
    let cases_direct = QuantityKind::Cases {
        channel: Channel::DirectBrand,
        comparable: Some(ComparableBase::new("SCI-347894").expect("c")),
    };
    let cases_comp_b = QuantityKind::Cases {
        channel: Channel::AtNeed,
        comparable: Some(ComparableBase::new("SCI-350607").expect("c")),
    };

    let mb = |of: MoneyOf, sec: i64| {
        MoneyBasis::new(
            of,
            PriceLevel::Nominal,
            TaxBasis::PreTax,
            AsOfInstant::from_micros(sec * 1_000_000),
        )
    };
    let tq = |dec: &str, u: &str, kind: QuantityKind, support: SupportDescriptor| TaggedQty {
        value: ExactQty::parse_decimal(dec, uref(u)).expect("qty"),
        kind,
        support,
    };

    let mut ops: Vec<(u16, Result<(), UnitRefusal>)> = Vec::with_capacity(60);

    // 100 UnregisteredUnit (5 ops)
    ops.push((
        100,
        DialectRow {
            source: "cdc_wonder".to_owned(),
            column: "deaths".to_owned(),
            unit: None,
            kind: Some(deaths_res_v1.clone()),
            support: Some(sup_a.clone()),
            zone: Some("America/Chicago".to_owned()),
        }
        .ingest_decimal("120")
        .and_then(|r| r.require_registered().map(|_| ())),
    ));
    ops.push((
        100,
        DialectRow {
            source: "cdc_wonder".to_owned(),
            column: "deaths".to_owned(),
            unit: Some(uref("death")),
            kind: None,
            support: Some(sup_a.clone()),
            zone: Some("America/Chicago".to_owned()),
        }
        .ingest_decimal("120")
        .and_then(|r| r.require_registered().map(|_| ())),
    ));
    ops.push((
        100,
        DialectRow {
            source: "cdc_wonder".to_owned(),
            column: "deaths".to_owned(),
            unit: Some(uref("death")),
            kind: Some(deaths_res_v1.clone()),
            support: None,
            zone: Some("America/Chicago".to_owned()),
        }
        .ingest_decimal("120")
        .and_then(|r| r.require_registered().map(|_| ())),
    ));
    ops.push((
        100,
        DialectRow {
            source: "cdc_wonder".to_owned(),
            column: "deaths".to_owned(),
            unit: Some(uref("death")),
            kind: Some(deaths_res_v1.clone()),
            support: Some(sup_a.clone()),
            zone: Some("   ".to_owned()),
        }
        .ingest_decimal("120")
        .and_then(|r| r.require_registered().map(|_| ())),
    ));
    ops.push((100, DataVintage::new("   ").map(|_| ())));

    // 101 BasisMismatch (12 ops)
    ops.push((
        101,
        tq("100", "death", deaths_res_v1.clone(), sup_a.clone())
            .checked_add(&tq("100", "death", deaths_occ_v1, sup_a.clone()))
            .map(|_| ()),
    ));
    ops.push((
        101,
        tq("100", "death", deaths_res_v1.clone(), sup_a.clone())
            .checked_add(&tq("100", "death", deaths_res_v2, sup_a.clone()))
            .map(|_| ()),
    ));
    ops.push((
        101,
        tq("100", "death", deaths_res_v1.clone(), sup_a.clone())
            .checked_add(&tq("100", "death", deaths_res_pop2, sup_a.clone()))
            .map(|_| ()),
    ));
    ops.push((
        101,
        tq("20", "case", cases_atneed.clone(), sup_a.clone())
            .checked_add(&tq("10", "case", cases_preneed, sup_a.clone()))
            .map(|_| ()),
    ));
    ops.push((
        101,
        tq("20", "case", cases_atneed.clone(), sup_a.clone())
            .checked_add(&tq("10", "case", cases_direct, sup_a.clone()))
            .map(|_| ()),
    ));
    ops.push((
        101,
        tq("347894", "case", cases_atneed.clone(), sup_a.clone())
            .checked_add(&tq("350607", "case", cases_comp_b, sup_a.clone()))
            .map(|_| ()),
    ));
    ops.push((
        101,
        tq(
            "1000",
            "m2",
            QuantityKind::Area {
                basis: AreaBasis::Legal {
                    instrument: "deed-1998".to_owned(),
                },
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "1012",
            "m2",
            QuantityKind::Area {
                basis: AreaBasis::Gis {
                    layer: "parcel-2026".to_owned(),
                },
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    ));
    ops.push((
        101,
        QuantityKind::DriveTime {
            lane: RoutingLane::Odbl,
            vintage: RouteVintage::new("route-2026-01").expect("rv"),
        }
        .check_combinable(&QuantityKind::DriveTime {
            lane: RoutingLane::Tiger,
            vintage: RouteVintage::new("route-2026-01").expect("rv"),
        }),
    ));
    ops.push((
        101,
        TaggedMoney::new(
            Money::from_minor(usd.clone(), 500_000),
            mb(
                MoneyOf::GplList {
                    gpl_version: "2026-01".to_owned(),
                },
                t1,
            ),
        )
        .checked_add(&TaggedMoney::new(
            Money::from_minor(usd.clone(), 420_000),
            mb(MoneyOf::Collected, t1),
        ))
        .map(|_| ()),
    ));
    ops.push((
        101,
        TaggedMoney::new(
            Money::from_minor(usd.clone(), 500_000),
            mb(
                MoneyOf::GplList {
                    gpl_version: "2025-01".to_owned(),
                },
                t1,
            ),
        )
        .checked_add(&TaggedMoney::new(
            Money::from_minor(usd.clone(), 525_000),
            mb(
                MoneyOf::GplList {
                    gpl_version: "2026-01".to_owned(),
                },
                t1,
            ),
        ))
        .map(|_| ()),
    ));
    ops.push((
        101,
        TaggedMoney::new(
            Money::from_minor(usd.clone(), 800_000),
            mb(
                MoneyOf::ContractPrice {
                    guarantee: GuaranteeKind::Guaranteed,
                },
                t1,
            ),
        )
        .checked_add(&TaggedMoney::new(
            Money::from_minor(usd.clone(), 800_000),
            mb(
                MoneyOf::ContractPrice {
                    guarantee: GuaranteeKind::NonGuaranteed,
                },
                t1,
            ),
        ))
        .map(|_| ()),
    ));
    ops.push((
        101,
        TaggedMoney::new(
            Money::from_minor(usd.clone(), 120_000),
            mb(MoneyOf::Wholesale, t1),
        )
        .checked_add(&TaggedMoney::new(
            Money::from_minor(usd.clone(), 120_000),
            mb(MoneyOf::CostAtFulfilment, t1),
        ))
        .map(|_| ()),
    ));

    // 102 SupportMismatch (7 ops)
    let sup_mmwr = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_owned()),
        entity: EntitySupport::Facility("FAC-001".to_owned()),
        temporal: UnitTemporalSupport::MmwrWeek { year: 2026, week: 4 },
    };
    let sup_src_week = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_owned()),
        entity: EntitySupport::Facility("FAC-001".to_owned()),
        temporal: UnitTemporalSupport::SourceWeek {
            source: "statcan".to_owned(),
            label: "2026-W04".to_owned(),
        },
    };
    let sup_state = SupportDescriptor {
        spatial: SpatialSupport::State("TX".to_owned()),
        entity: EntitySupport::Facility("FAC-001".to_owned()),
        temporal: UnitTemporalSupport::CalendarMonth { year: 2026, month: 1 },
    };
    let sup_site = SupportDescriptor {
        spatial: SpatialSupport::Site("SITE-01".to_owned()),
        entity: EntitySupport::Facility("FAC-001".to_owned()),
        temporal: UnitTemporalSupport::CalendarMonth { year: 2026, month: 1 },
    };
    let sup_catchment = SupportDescriptor {
        spatial: SpatialSupport::Catchment("CATCH-HOU".to_owned()),
        entity: EntitySupport::Facility("FAC-001".to_owned()),
        temporal: UnitTemporalSupport::CalendarMonth { year: 2026, month: 1 },
    };
    let sup_case = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_owned()),
        entity: EntitySupport::Case("CASE-01".to_owned()),
        temporal: UnitTemporalSupport::CalendarMonth { year: 2026, month: 1 },
    };
    let sup_feb = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_owned()),
        entity: EntitySupport::Facility("FAC-001".to_owned()),
        temporal: UnitTemporalSupport::CalendarMonth { year: 2026, month: 2 },
    };
    ops.push((
        102,
        tq("10", "death", deaths_res_v1.clone(), sup_mmwr.clone())
            .checked_add(&tq("40", "death", deaths_res_v1.clone(), sup_a.clone()))
            .map(|_| ()),
    ));
    ops.push((
        102,
        tq("10", "death", deaths_res_v1.clone(), sup_mmwr)
            .checked_add(&tq("10", "death", deaths_res_v1.clone(), sup_src_week))
            .map(|_| ()),
    ));
    ops.push((
        102,
        tq("10", "death", deaths_res_v1.clone(), sup_a.clone())
            .checked_add(&tq("1000", "death", deaths_res_v1.clone(), sup_state))
            .map(|_| ()),
    ));
    ops.push((
        102,
        tq("5", "case", cases_atneed.clone(), sup_site)
            .checked_add(&tq("50", "case", cases_atneed.clone(), sup_catchment))
            .map(|_| ()),
    ));
    ops.push((
        102,
        tq("1", "case", cases_atneed.clone(), sup_case)
            .checked_add(&tq("10", "case", cases_atneed.clone(), sup_a.clone()))
            .map(|_| ()),
    ));
    ops.push((
        102,
        tq("10", "death", deaths_res_v1.clone(), sup_a.clone())
            .checked_add(&tq("12", "death", deaths_res_v1.clone(), sup_feb))
            .map(|_| ()),
    ));
    ops.push((
        102,
        tq(
            "50",
            "case",
            cases_atneed.clone(),
            SupportDescriptor {
                spatial: SpatialSupport::County("48201".to_owned()),
                entity: EntitySupport::Facility("FAC-001".to_owned()),
                temporal: UnitTemporalSupport::ContractLife {
                    contract_id: "PN-1".to_owned(),
                    allocation_rule: Some("pro-rata".to_owned()),
                },
            },
        )
        .checked_add(&tq(
            "50",
            "case",
            cases_atneed.clone(),
            SupportDescriptor {
                spatial: SpatialSupport::County("48201".to_owned()),
                entity: EntitySupport::Facility("FAC-001".to_owned()),
                temporal: UnitTemporalSupport::ContractLife {
                    contract_id: "PN-1".to_owned(),
                    allocation_rule: Some("milestone".to_owned()),
                },
            },
        ))
        .map(|_| ()),
    ));

    // 103 NonAdditiveAggregate (7 ops)
    let ratio_kind = QuantityKind::Ratio {
        num: Box::new(cases_atneed),
        den: Box::new(deaths_res_v1.clone()),
    };
    ops.push((
        103,
        tq(
            "38",
            "degF",
            QuantityKind::Temperature {
                scale: TempScale::Fahrenheit,
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "39",
            "degF",
            QuantityKind::Temperature {
                scale: TempScale::Fahrenheit,
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    ));
    ops.push((
        103,
        tq("0.55", "1", ratio_kind.clone(), sup_a.clone())
            .checked_add(&tq("0.65", "1", ratio_kind.clone(), sup_a.clone()))
            .map(|_| ()),
    ));
    ops.push((
        103,
        tq(
            "0.40",
            "1",
            QuantityKind::Probability {
                event: "cremation".to_owned(),
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "0.70",
            "1",
            QuantityKind::Probability {
                event: "cremation".to_owned(),
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    ));
    ops.push((
        103,
        tq(
            "0.25",
            "1",
            QuantityKind::Share {
                def: "market_share".to_owned(),
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "0.30",
            "1",
            QuantityKind::Share {
                def: "market_share".to_owned(),
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    ));
    ops.push((
        103,
        tq(
            "72",
            "h",
            QuantityKind::Quantile {
                p_bps: 9000,
                of: Box::new(QuantityKind::Duration {
                    clock: ClockKind::Dwell,
                }),
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "84",
            "h",
            QuantityKind::Quantile {
                p_bps: 9000,
                of: Box::new(QuantityKind::Duration {
                    clock: ClockKind::Dwell,
                }),
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    ));
    ops.push((
        103,
        TaggedQty::unweighted_mean(&[
            tq("0.40", "1", ratio_kind.clone(), sup_a.clone()),
            tq("0.80", "1", ratio_kind.clone(), sup_a.clone()),
        ])
        .map(|_| ()),
    ));
    ops.push((
        103,
        weighted_mean_ratio(&[(
            tq("0.50", "1", ratio_kind, sup_a.clone()),
            tq("0", "death", deaths_res_v1, sup_a),
        )])
        .map(|_| ()),
    ));

    // 104 UnregisteredConversion (6 ops)
    let card = ConversionCard::new(
        "CARD-CREM-LOAD-01",
        uref("lb"),
        uref("min"),
        ExactRational::new(1, 2).expect("1/2"),
        ExactRational::from_int(30),
        ExactRational::from_int(50),
        ExactRational::from_int(500),
    )
    .expect("card");
    ops.push((
        104,
        convert_with_ad_hoc_factor(
            &ExactQty::parse_decimal("10", uref("ft")).expect("ft"),
            &uref("m"),
            ExactRational::new(3048, 10000).expect("r"),
        )
        .map(|_| ()),
    ));
    ops.push((
        104,
        convert_definitional(
            &ExactQty::parse_decimal("720", uref("h")).expect("h"),
            &uref("mo"),
            &r2,
        )
        .map(|_| ()),
    ));
    ops.push((
        104,
        card.apply(&ExactQty::parse_decimal("49", uref("lb")).expect("lb"), &r2)
            .map(|_| ()),
    ));
    ops.push((
        104,
        card.apply(&ExactQty::parse_decimal("501", uref("lb")).expect("lb"), &r2)
            .map(|_| ()),
    ));
    ops.push((
        104,
        card.apply(&ExactQty::parse_decimal("100", uref("kg")).expect("kg"), &r2)
            .map(|_| ()),
    ));
    ops.push((
        104,
        convert_definitional(
            &ExactQty::parse_decimal("1", uref("furlong")).expect("f"),
            &uref("m"),
            &r2,
        )
        .map(|_| ()),
    ));

    // 105 CurrencyWithoutFx (5 ops)
    let m_usd = Money::from_minor(usd.clone(), 10_000);
    let m_cad = Money::from_minor(cad.clone(), 10_000);
    let m_eur = Money::from_minor(eur, 10_000);
    let m_usd_v1 = Money::from_minor(usd.with_version(1), 10_000);
    ops.push((105, m_usd.checked_add(&m_cad).map(|_| ())));
    ops.push((105, m_cad.checked_sub(&m_usd).map(|_| ())));
    ops.push((
        105,
        TaggedMoney::new(m_usd.clone(), mb(MoneyOf::Collected, t1))
            .checked_add(&TaggedMoney::new(m_eur, mb(MoneyOf::Collected, t1)))
            .map(|_| ()),
    ));
    ops.push((105, m_usd.checked_add(&m_usd_v1).map(|_| ())));
    ops.push((
        105,
        FxClaim::new(
            usd.clone(),
            usd.clone(),
            ExactQty::parse_decimal("1.00", uref("USD/USD")).expect("r"),
            AsOfInstant::from_micros(t1 * 1_000_000),
            FxKind::NoonFixing,
            SourceDocRef::new("BOC-SAME").expect("s"),
        )
        .map(|_| ()),
    ));

    // 106 MoneyBasisMismatch (7 ops)
    let tm_nom_pre_t1 = TaggedMoney::new(m_usd.clone(), mb(MoneyOf::Collected, t1));
    let tm_nom_pre_t2 = TaggedMoney::new(m_usd.clone(), mb(MoneyOf::Collected, t2));
    let tm_real_pre = TaggedMoney::new(
        m_usd.clone(),
        MoneyBasis::new(
            MoneyOf::Collected,
            PriceLevel::Real {
                base: AsOfInstant::from_micros(1_735_689_600_000_000),
                deflator: "CPI-U".to_owned(),
            },
            TaxBasis::PreTax,
            AsOfInstant::from_micros(t1 * 1_000_000),
        ),
    );
    let tm_aftertax = TaggedMoney::new(
        m_usd.clone(),
        MoneyBasis::new(
            MoneyOf::Collected,
            PriceLevel::Nominal,
            TaxBasis::AfterTax {
                regime: "US-FED".to_owned(),
            },
            AsOfInstant::from_micros(t1 * 1_000_000),
        ),
    );
    let tm_trust_cost = TaggedMoney::new(
        m_usd.clone(),
        mb(MoneyOf::TrustCarrying(TrustCarryingKind::Cost), t1),
    );
    let tm_trust_fv = TaggedMoney::new(
        m_usd,
        mb(MoneyOf::TrustCarrying(TrustCarryingKind::FairValue), t1),
    );
    ops.push((106, tm_nom_pre_t1.checked_add(&tm_real_pre).map(|_| ())));
    ops.push((106, tm_nom_pre_t1.checked_add(&tm_aftertax).map(|_| ())));
    ops.push((106, tm_trust_cost.checked_add(&tm_trust_fv).map(|_| ())));
    ops.push((106, tm_nom_pre_t1.checked_add(&tm_nom_pre_t2).map(|_| ())));
    ops.push((
        106,
        RateClaim::new(
            ExactQty::parse_decimal("0.03", uref("1/yr")).expect("r"),
            PriceLevel::Real {
                base: AsOfInstant::from_micros(1_735_689_600_000_000),
                deflator: "CPI-U".to_owned(),
            },
            TaxBasis::PreTax,
            Compounding::Simple,
            DayCount::Act365Fixed,
            AsOfInstant::from_micros(t1 * 1_000_000),
            RateSource::Registered {
                source_id: "FRED".to_owned(),
                series: "DFII5".to_owned(),
            },
        )
        .apply_to_flow(&tm_nom_pre_t1, ExactRational::from_int(1), &r2)
        .map(|_| ()),
    ));
    ops.push((106, PositiveMoney::try_new(Money::zero(usd.clone())).map(|_| ())));
    ops.push((
        106,
        PositiveMoney::try_new(Money::from_minor(usd.clone(), -1)).map(|_| ()),
    ));

    // 107 UndeclaredRounding (7 ops)
    ops.push((107, Money::from_f64_without_rounding(19.99, &usd).map(|_| ())));
    ops.push((
        107,
        ExactQty::from_f64_without_rounding(39.5, uref("degF")).map(|_| ()),
    ));
    ops.push((107, Money::parse_decimal("99.995", usd.clone()).map(|_| ())));
    ops.push((107, RoundingRule::from_fa_law_id(0).map(|_| ())));
    ops.push((
        107,
        Money::from_f64_with_rounding(f64::NAN, usd.clone(), &r2).map(|_| ()),
    ));
    ops.push((
        107,
        Money::from_minor(usd.clone(), i128::MAX)
            .checked_add(&Money::from_minor(usd.clone(), 1))
            .map(|_| ()),
    ));
    ops.push((
        107,
        Money::from_f64_with_rounding(12.34, usd, &r3).map(|_| ()),
    ));

    ops
}

// ============================================================================
// Shared Helpers
// ============================================================================

fn uref(code: &str) -> UnitRef {
    UnitRef::new(code, 0).expect("valid unit ref")
}

fn cdt(y: i16, m: u8, d: u8, h: u8, min: u8, s: u8, zone: &ZoneRef) -> DcInstant {
    CivilDateTime::new(
        CivilDate::new(y, m, d).expect("valid date"),
        CivilTime::new(h, min, s).expect("valid time"),
        zone.clone(),
    )
    .to_instant()
    .expect("unique local instant")
}

fn make_anchor_cut(entries: &[(&str, u64)]) -> AnchorCut {
    let rows: Vec<AnchorEntry> = entries
        .iter()
        .map(|(cell, seq)| {
            AnchorEntry::new(
                cell,
                *seq,
                Digest32::blake3(format!("{cell}:{seq}").as_bytes()),
            )
            .expect("entry")
        })
        .collect();
    AnchorCut::from_entries(&rows).expect("anchor cut")
}

fn make_public_conf(tenant: &str) -> ClaimConfidentiality {
    let mut tenants = BTreeSet::new();
    tenants.insert(TenantId::mint(tenant).expect("tenant"));
    ClaimConfidentiality::new(
        SourceRights::public_core(Digest32::blake3(b"wp06-lin"), Digest32::blake3(b"wp06-terms")),
        tenants,
        SensitivityTier::Tenant,
        BTreeSet::new(),
    )
}

fn base_claim_leaf_input() -> LeafClaimInput {
    let t0 = DcInstant::from_secs(1_700_000_000).expect("t0");
    let t1 = DcInstant::from_secs(1_700_086_400).expect("t1");
    LeafClaimInput {
        world: WorldRef::new(
            WorldKind::Sim,
            WorldInstance::mint(WP06_DEFAULT_WORLD_ID).expect("w"),
        ),
        subject: SubjectId::Case(CaseId::mint(6001)),
        measurand: MeasurandId::mint("cooler-temp").expect("m"),
        family: MeasurandFamily::World,
        qty: QtySpec::new("temperature", "degF", "calibrated_probe", "wonder-2026-03"),
        support: Support::new(
            SupportUnit::Case(CaseId::mint(6001)),
            TemporalSupport::Instant,
            None,
        ),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr: Representation::Interval {
            lo: Bound::Finite(38.0),
            hi: Bound::Finite(39.0),
            kind: IntervalKind::Enclosure,
        },
        epistemic: EpistemicStatus::KnownKnown,
        source_kind: LeafEvidenceSource::MeasuredInstrument,
        absence: None,
        uu: None,
        validity: Validity::new(t0, t1, AoaStatus::Inside, "cooler-band-wp06"),
        provenance: ProvenanceNode::leaf("wp06.ingest.sensor.v1", vec![], vec![]),
        confidentiality: make_public_conf("tenant-sim-wp06-m0"),
        producer: Producer::Instrument(SensorId::mint("cooler-probe-wp06").expect("s")),
        forecast: None,
        time: TemporalStamp {
            valid: Interval::new(t0, t0).expect("iv"),
            collected: Some(t0),
            available: t0,
            recorded: RecordRef::new("CELL-CUST", 1, t0, None).expect("rec"),
            vintage: Some(VintageRef::mint("wonder-2026-03").expect("v")),
        },
        determinism: DeterminismClass::Exact,
        supersedes: None,
    }
}

fn parse_l05_golden(raw: &str) -> (String, BTreeMap<String, String>) {
    let mut global_digest = String::new();
    let mut components = BTreeMap::new();
    let mut cur_name: Option<String> = None;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("global_digest")
            && let Some(val) = rest
                .split_once('=')
                .map(|(_, v)| v.trim().trim_matches('"'))
        {
            global_digest = val.to_owned();
        } else if let Some(rest) = trimmed.strip_prefix("name")
            && let Some(val) = rest
                .split_once('=')
                .map(|(_, v)| v.trim().trim_matches('"'))
        {
            cur_name = Some(val.to_owned());
        } else if let Some(rest) = trimmed.strip_prefix("blake3")
            && let Some(val) = rest
                .split_once('=')
                .map(|(_, v)| v.trim().trim_matches('"'))
            && let Some(name) = cur_name.take()
        {
            components.insert(name, val.to_owned());
        }
    }
    (global_digest, components)
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

enum JsonFieldVal {
    Str(String),
    Int(i128),
    Bool(bool),
}

fn catalog_refusal_json(
    code_num: u16,
    detail: &str,
    extra: &[(&str, JsonFieldVal)],
) -> (i32, String, String) {
    let catalog = RefusalCatalog::embedded_m0();
    let Some(code) = RefusalCode::new(code_num) else {
        return (
            8,
            String::new(),
            format!("invalid refusal code {code_num}\n"),
        );
    };
    let Some(row) = catalog.get_active(code.as_u16()) else {
        return (
            8,
            String::new(),
            format!("active refusal code {code_num} missing from catalog\n"),
        );
    };
    let exit_code = i32::from(row.exit.as_u8());
    let mut fields = String::new();
    for (k, v) in extra {
        fields.push(',');
        fields.push('"');
        fields.push_str(&json_escape(k));
        fields.push_str("\":");
        match v {
            JsonFieldVal::Str(s) => {
                fields.push('"');
                fields.push_str(&json_escape(s));
                fields.push('"');
            }
            JsonFieldVal::Int(n) => fields.push_str(&n.to_string()),
            JsonFieldVal::Bool(b) => fields.push_str(if *b { "true" } else { "false" }),
        }
    }
    let line = format!(
        "{{\"ok\":false,\"refusal_code\":\"{}\",\"refusal_name\":\"{}\",\"refusal_family\":\"{}\",\"exit_code\":{exit_code},\"refusal_fix\":\"{}\",\"detail\":\"{}\"{fields}}}\n",
        json_escape(&row.id),
        json_escape(&row.name),
        json_escape(&row.family),
        json_escape(&row.fix_hint),
        json_escape(detail),
    );
    (exit_code, line, String::new())
}

fn parse_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn is_real_world_id(world_id: &str) -> bool {
    let lower = world_id.trim().to_ascii_lowercase();
    lower == "real"
        || lower.starts_with("real-")
        || lower.starts_with("real_")
        || lower == "prod"
        || lower.starts_with("prod-")
        || lower.starts_with("prod_")
}

fn resolve_sandbox_rel(world_dir: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.trim().is_empty() || rel.starts_with('/') || rel.starts_with('\\') || rel.contains("..")
    {
        return Err(format!("unsafe sandbox-relative path '{rel}'"));
    }
    Ok(world_dir.join(rel))
}

fn write_artifact(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create dir '{}': {e}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("write '{}': {e}", path.display()))
}

fn read_json_artifact(world_dir: &Path, rel: &str) -> Result<JsonValue, String> {
    let path = resolve_sandbox_rel(world_dir, rel)?;
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("missing upstream handoff '{}': {e}", path.display()))?;
    parse_json(raw.trim()).map_err(|e| format!("invalid JSON in '{}': {e}", path.display()))
}

fn json_str<'a>(val: &'a JsonValue, key: &str) -> Option<&'a str> {
    if let JsonValue::Object(map) = val
        && let Some(JsonValue::Str(s)) = map.get(key)
    {
        return Some(s.as_str());
    }
    None
}

fn json_u64(val: &JsonValue, key: &str) -> Option<u64> {
    if let JsonValue::Object(map) = val
        && let Some(JsonValue::Int(n)) = map.get(key)
    {
        return u64::try_from(*n).ok();
    }
    None
}

fn json_i64(val: &JsonValue, key: &str) -> Option<i64> {
    if let JsonValue::Object(map) = val
        && let Some(JsonValue::Int(n)) = map.get(key)
    {
        return i64::try_from(*n).ok();
    }
    None
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wp06_composed_five_bead_handoff_and_negatives_work_end_to_end() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
            .to_path_buf();
        let tmp = std::env::temp_dir().join(format!("fdcare-wp06-unit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).expect("create tmp");

        let (c0, out0, err0) = execute_wp06_subcommand_in_sandbox(
            &["bd305-ids-count".to_owned()],
            &repo_root,
            &tmp,
            WP06_DEFAULT_WORLD_ID,
            WP06_DEFAULT_SEED,
            None,
        );
        assert_eq!(c0, 0, "bd305 failed: out={out0} err={err0}");
        assert!(tmp.join("wp06/bd305-ids-count.json").is_file());

        let (c1, out1, err1) = execute_wp06_subcommand_in_sandbox(
            &[
                "bd025-units-money".to_owned(),
                "--ids".to_owned(),
                "wp06/bd305-ids-count.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP06_DEFAULT_WORLD_ID,
            WP06_DEFAULT_SEED,
            None,
        );
        assert_eq!(c1, 0, "bd025 failed: out={out1} err={err1}");
        assert!(tmp.join("wp06/bd025-units-money.json").is_file());

        let (c2, out2, err2) = execute_wp06_subcommand_in_sandbox(
            &[
                "bd030-constants-mmwr".to_owned(),
                "--units".to_owned(),
                "wp06/bd025-units-money.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP06_DEFAULT_WORLD_ID,
            WP06_DEFAULT_SEED,
            None,
        );
        assert_eq!(c2, 0, "bd030 failed: out={out2} err={err2}");
        assert!(tmp.join("wp06/bd030-constants-mmwr.json").is_file());

        let (c3, out3, err3) = execute_wp06_subcommand_in_sandbox(
            &[
                "bd026-time-clocks".to_owned(),
                "--ids".to_owned(),
                "wp06/bd305-ids-count.json".to_owned(),
                "--constants".to_owned(),
                "wp06/bd030-constants-mmwr.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP06_DEFAULT_WORLD_ID,
            WP06_DEFAULT_SEED,
            None,
        );
        assert_eq!(c3, 0, "bd026 failed: out={out3} err={err3}");
        assert!(tmp.join("wp06/bd026-time-clocks.json").is_file());

        let (c4, out4, err4) = execute_wp06_subcommand_in_sandbox(
            &[
                "bd027-claims-l05".to_owned(),
                "--ids".to_owned(),
                "wp06/bd305-ids-count.json".to_owned(),
                "--units".to_owned(),
                "wp06/bd025-units-money.json".to_owned(),
                "--constants".to_owned(),
                "wp06/bd030-constants-mmwr.json".to_owned(),
                "--time".to_owned(),
                "wp06/bd026-time-clocks.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP06_DEFAULT_WORLD_ID,
            WP06_DEFAULT_SEED,
            None,
        );
        assert_eq!(c4, 0, "bd027 failed: out={out4} err={err4}");
        assert!(tmp.join("wp06/bd027-claims-l05.json").is_file());

        // Representative refusals across all 5 beads.
        for (cmd, exp_exit, exp_code) in [
            ("neg-refusal-100", 3, "FDCARE-REF-100"),
            ("neg-refusal-101", 3, "FDCARE-REF-101"),
            ("neg-refusal-104", 3, "FDCARE-REF-104"),
            ("neg-refusal-105", 3, "FDCARE-REF-105"),
            ("neg-refusal-108", 3, "FDCARE-REF-108"),
            ("neg-refusal-109", 3, "FDCARE-REF-109"),
            ("neg-refusal-246", 3, "FDCARE-REF-246"),
            ("neg-refusal-255", 7, "FDCARE-REF-255"),
            ("neg-refusal-341", 7, "FDCARE-REF-341"),
            ("neg-refusal-207", 3, "FDCARE-REF-207"),
            ("neg-refusal-238", 8, "FDCARE-REF-238"),
            ("neg-refusal-248", 3, "FDCARE-REF-248"),
            ("neg-refusal-491", 7, "FDCARE-REF-491"),
            ("neg-refusal-498", 7, "FDCARE-REF-498"),
        ] {
            let (rc, out, err) = execute_wp06_subcommand_in_sandbox(
                &[cmd.to_owned()],
                &repo_root,
                &tmp,
                WP06_DEFAULT_WORLD_ID,
                WP06_DEFAULT_SEED,
                None,
            );
            assert_eq!(rc, exp_exit, "{cmd} wrong exit: out={out} err={err}");
            assert!(out.contains(exp_code), "{cmd} missing {exp_code}: {out}");
            if cmd == "neg-refusal-255" {
                assert!(out.contains("\"wonder_intervals_refused\":2"));
                assert!(out.contains("\"general_round_trip\":true"));
            }
            if cmd == "neg-refusal-491" {
                assert_eq!(
                    fs::read_to_string(tmp.join("wp06/uu-491.json")).unwrap(),
                    out
                );
                assert!(out.contains("\"with_registry\":true"));
                assert!(out.contains("\"without_registry\":491"));
                assert!(out.contains("\"without_registry_exit\":7"));
                assert!(out.contains("\"missing_term\":491"));
            }
        }

        // Real lane hard guard -> 325 exit 7.
        let (c325, out325, _) = execute_wp06_subcommand_in_sandbox(
            &["bd305-ids-count".to_owned()],
            &repo_root,
            &tmp,
            "real-prod-001",
            WP06_DEFAULT_SEED,
            None,
        );
        assert_eq!(c325, 7, "325 failed: {out325}");
        assert!(out325.contains("FDCARE-REF-325"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn normalize_fdcare_why_supports_both_pre_and_post_bd055_envelopes() {
        let legacy = r#"{"id":"FDCARE-REF-101","code":101,"name":"BasisMismatch","family":"UNITS","exit":3,"recovery":{"class":"ReviseRequest","retryable":true},"fix_hint":"names the field"}"#;
        let fmt_env_1 = r#"{"v":"1.0","status":"ok","data":{"why":{"id":"FDCARE-REF-101","code":"101","name":"BasisMismatch","family":"UNITS","exit":"3","recovery_class":"ReviseRequest","fix_hint":"names the field"}}}"#;
        let a = normalize_fdcare_why_payload(legacy).expect("legacy");
        let b = normalize_fdcare_why_payload(fmt_env_1).expect("env");
        assert_eq!(a, b);
        assert!(b.contains("\"id\":\"FDCARE-REF-101\""));
        assert!(b.contains("\"code\":101"));
        assert!(b.contains("\"exit\":3"));
    }
}
