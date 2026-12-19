//! Selective count/rate views over a caller-declared complete support universe.
//!
//! The bounded S0 complementary-suppression proof checks every retained view and
//! every declared equality, including equalities whose total is withheld. This
//! module selects useful source observations; it never computes a source total,
//! imputes a protected count, authenticates a geography, or authorizes export.
//! Supplied declarations and complete external release history still require an
//! authenticated crossing. In particular, the retained inputs are internal
//! provenance, not part of the numeric projection in `CheckedCountRelease::rows`.

use std::collections::BTreeMap;
use std::fmt;

use fdcare_core::count::CountCell;
use fdcare_core::ids::Digest32;
use fdcare_core::rights::firewall::{
    CountRelease, ReleasedCell, ReleasedMargin, guard_255_back_solve,
};
use fdcare_core::rights::{
    CellKey, CellStatus, CodingVersion, LicenceObligation, NotShownReason, Purpose,
    RateCell, SourceRights, WonderCell,
};

use super::{
    CellReliability, DemandSource, EditionReliabilityRules, MortalityMeasure,
    ReliabilityState, assess_wonder_cell,
};

const MAX_KEYS: usize = 32;
const MAX_SUPPORT_MARGINS: usize = 8;
const MAX_MEMBER_REFERENCES: usize = 128;
const MAX_VINTAGES: usize = 8;
const MAX_PROOF_VARIABLES: usize = 128;
const MAX_FIELD_BYTES: usize = 4_096;
const MAX_CONTEXT_BYTES: usize = 65_536;
const MAX_RIGHTS_ENTRIES: usize = 32;
// Source keys cannot occupy this namespace. Auxiliary variables are local proof
// devices, not geography codes or released/source observations.
const AUX_GEO_PREFIX: &str = "\0fdcare-release-aux-v1:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReleaseError {
    code: u16,
    reason: &'static str,
}

impl ReleaseError {
    const fn new(code: u16, reason: &'static str) -> Self {
        Self { code, reason }
    }

    #[must_use]
    pub const fn code(self) -> u16 { self.code }

    #[must_use]
    pub const fn reason(self) -> &'static str { self.reason }

    #[must_use]
    pub const fn exit_code(self) -> u8 {
        if matches!(self.code, 253..=260 | 265) { 7 } else { 3 }
    }
}

impl fmt::Display for ReleaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{}: {}", self.code, self.reason)
    }
}

impl std::error::Error for ReleaseError {}

/// Explicit source/basis/measure and the identity of the support declaration.
/// These supplied labels are not evidence that the publisher authenticated them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseSupportContext {
    pub source: DemandSource,
    pub source_id: String,
    pub measure: MortalityMeasure,
    pub declaration: Digest32,
}

/// A declared disjoint sum at one period and stratum, with a real source total.
/// Members are exact `CellKey`s. No label parsing, geographic inference, age
/// conversion, or weekly-to-monthly allocation supplies absent relationships.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReleaseSupportMargin {
    pub total: CellKey,
    pub members: Vec<CellKey>,
}

/// Frozen complete universe and explicit, value-independent requested mask.
/// The caller must freeze this mask before inspecting protected source values.
/// An unsafe requested set refuses in full; this API never tries another mask.
///
/// Bounds are deliberately below S0's proof caps: at most 32 source keys, eight
/// support equalities and eight retained vintages. Source classifications and
/// support equalities also consume proof auxiliaries; a conservative combined
/// bound of 128 variables may limit a history earlier. S0 work/memory/arithmetic
/// caps remain authoritative.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountReleasePlan {
    context: ReleaseSupportContext,
    universe: Vec<CellKey>,
    margins: Vec<ReleaseSupportMargin>,
    release_keys: Vec<CellKey>,
    digest: Digest32,
}

impl CountReleasePlan {
    pub fn new(
        context: ReleaseSupportContext,
        mut universe: Vec<CellKey>,
        mut margins: Vec<ReleaseSupportMargin>,
        mut release_keys: Vec<CellKey>,
    ) -> Result<Self, ReleaseError> {
        if universe.is_empty() || universe.len() > MAX_KEYS
            || margins.len() > MAX_SUPPORT_MARGINS || release_keys.len() > universe.len()
        {
            return Err(invalid("release plan exceeds its bounded complete universe"));
        }
        let mut bytes = 0;
        account_field(&context.source_id, &mut bytes)?;
        for key in universe.iter().chain(&release_keys) {
            account_key(key, &mut bytes)?;
        }
        let mut references = 0_usize;
        for margin in &margins {
            references = references.checked_add(margin.members.len())
                .ok_or_else(|| invalid("too many declared support members"))?;
            if margin.members.len() < 2 || references > MAX_MEMBER_REFERENCES {
                return Err(invalid("declared sum is empty, singular or oversized"));
            }
            account_key(&margin.total, &mut bytes)?;
            for key in &margin.members { account_key(key, &mut bytes)?; }
        }
        universe.sort();
        if universe.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(invalid("release universe repeats a source support key"));
        }
        release_keys.sort();
        if release_keys.windows(2).any(|pair| pair[0] == pair[1])
            || release_keys.iter().any(|key| universe.binary_search(key).is_err())
        {
            return Err(invalid("requested mask repeats or names an undeclared source key"));
        }
        for margin in &mut margins {
            margin.members.sort();
            if universe.binary_search(&margin.total).is_err()
                || margin.members.windows(2).any(|pair| pair[0] == pair[1])
                || margin.members.iter().any(|key| {
                    key == &margin.total || universe.binary_search(key).is_err()
                        || key.period != margin.total.period || key.stratum != margin.total.stratum
                })
            {
                return Err(invalid("support sum repeats, omits or changes a declared support"));
            }
        }
        margins.sort();
        if margins.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(invalid("release plan repeats a support equality"));
        }
        let mut encoded = b"fdcare:demand-count-release-plan:v1\0".to_vec();
        encode_string(context.source.lane(), &mut encoded);
        encode_string(&context.source_id, &mut encoded);
        encoded.push(measure_tag(context.measure));
        encoded.extend_from_slice(context.declaration.as_bytes());
        encode_keys(&universe, &mut encoded);
        encoded.extend_from_slice(&(margins.len() as u64).to_le_bytes());
        for margin in &margins {
            margin.total.encode_canonical(&mut encoded);
            encode_keys(&margin.members, &mut encoded);
        }
        encode_keys(&release_keys, &mut encoded);
        let digest = Digest32::blake3(&encoded);
        Ok(Self { context, universe, margins, release_keys, digest })
    }

    #[must_use]
    pub const fn context(&self) -> &ReleaseSupportContext { &self.context }

    #[must_use]
    pub fn universe(&self) -> &[CellKey] { &self.universe }

    #[must_use]
    pub fn margins(&self) -> &[ReleaseSupportMargin] { &self.margins }

    #[must_use]
    pub fn release_keys(&self) -> &[CellKey] { &self.release_keys }

    #[must_use]
    pub const fn digest(&self) -> Digest32 { self.digest }
}

/// Immutable interpreted input with its own source-edition rules and rights.
/// Withheld original counts, rate flags, source support, lag and revisions remain
/// here; projection policy never rewrites the supplied `WonderCell`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInputCell {
    pub cell: WonderCell,
    pub rules: EditionReliabilityRules,
    pub rights: SourceRights,
}

#[derive(Clone, Copy, Debug)]
pub struct ReleaseBatch<'a> {
    pub source: DemandSource,
    pub vintage: Digest32,
    pub declaration: Digest32,
    /// Exactly the complete plan universe, including missing/withdrawn cells.
    pub cells: &'a [ReleaseInputCell],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountWithholding {
    /// Every nonselected cell uses the same marker, without primary, zero,
    /// complementary, availability or failed-candidate clues.
    Protection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseCount {
    Exact(u64),
    Withheld(CountWithholding),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RateWithholding {
    CountWithheld,
    SourceUnavailable,
    SourceReliability,
    ProgramMinimumDeaths,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseRate {
    /// The original source rate and supplied confidence limits, never estimated.
    Source {
        value_per_100k_micros: i64,
        ci95_lo_micros: i64,
        ci95_hi_micros: i64,
    },
    Withheld(RateWithholding),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseProofStatus {
    /// Every value 0..=9 remains feasible for each protected key under the
    /// supplied complete history and support declarations. This is a checked
    /// mathematical view, not source authentication or publication permission.
    DeclaredHistoryChecked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseViewRow {
    pub key: CellKey,
    /// Present only beside an exact count: a hash of a withheld source point or
    /// its rule assessment could disclose that point by enumeration.
    pub source_cell: Option<Digest32>,
    pub count: ReleaseCount,
    pub rate: ReleaseRate,
    /// Withheld counts carry no threshold verdict or source-cell identity.
    pub reliability: Option<CellReliability>,
}

/// Checked preview bound to exactly one previous history; fields are immutable.
/// `rows()` is the numeric projection. `retained_inputs()` contains internal
/// source evidence and must not be serialized as a public release payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCountRelease {
    vintage: Digest32,
    plan: Digest32,
    previous_history: Digest32,
    inputs: Vec<ReleaseInputCell>,
    rows: Vec<ReleaseViewRow>,
    rights: SourceRights,
    input_digest: Digest32,
    proof_digest: Digest32,
    digest: Digest32,
}

impl CheckedCountRelease {
    #[must_use]
    pub const fn vintage(&self) -> Digest32 { self.vintage }

    #[must_use]
    pub const fn plan(&self) -> Digest32 { self.plan }

    #[must_use]
    pub const fn previous_history(&self) -> Digest32 { self.previous_history }

    #[must_use]
    pub fn rows(&self) -> &[ReleaseViewRow] { &self.rows }

    #[must_use]
    pub fn retained_inputs(&self) -> &[ReleaseInputCell] { &self.inputs }

    #[must_use]
    pub const fn rights(&self) -> &SourceRights { &self.rights }

    #[must_use]
    pub const fn input_digest(&self) -> Digest32 { self.input_digest }

    #[must_use]
    pub const fn proof_digest(&self) -> Digest32 { self.proof_digest }

    #[must_use]
    pub const fn proof_status(&self) -> ReleaseProofStatus {
        ReleaseProofStatus::DeclaredHistoryChecked
    }

    #[must_use]
    pub const fn digest(&self) -> Digest32 { self.digest }
}

/// Append-only checked views for one frozen plan. No query or new vintage can
/// discard a previous numerical disclosure or protected source key. Preview is
/// read-only; refused or stale previews leave the entire retained state intact.
/// A caller cannot claim this object covers releases omitted before construction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountReleaseHistory {
    plan: CountReleasePlan,
    retained: Vec<CheckedCountRelease>,
    digest: Digest32,
}

impl CountReleaseHistory {
    #[must_use]
    pub fn new(plan: CountReleasePlan) -> Self {
        let mut bytes = b"fdcare:demand-count-release-history:v1\0".to_vec();
        bytes.extend_from_slice(plan.digest.as_bytes());
        Self { plan, retained: Vec::new(), digest: Digest32::blake3(&bytes) }
    }

    #[must_use]
    pub const fn plan(&self) -> &CountReleasePlan { &self.plan }

    #[must_use]
    pub fn retained(&self) -> &[CheckedCountRelease] { &self.retained }

    #[must_use]
    pub const fn digest(&self) -> Digest32 { self.digest }

    /// Check exactly the frozen requested mask, without adaptive fallback.
    /// Every requested key must have an original released count >=10; S0 must
    /// prove the entire historical view preserves complete protected support.
    /// Any failure returns no view. Refusals and retained source provenance are
    /// internal, not public payloads or an adaptive query protocol. A source rate
    /// additionally needs both the edition rule and the separate program floor.
    pub fn preview(&self, batch: ReleaseBatch<'_>) -> Result<CheckedCountRelease, ReleaseError> {
        if self.retained.len() >= MAX_VINTAGES {
            return Err(invalid("retained release history exceeds its bounded vintage count"));
        }
        if batch.source != self.plan.context.source
            || batch.declaration != self.plan.context.declaration
        {
            return Err(invalid("batch source or support declaration differs from the frozen plan"));
        }
        if self.retained.iter().any(|entry| entry.vintage == batch.vintage) {
            return Err(ReleaseError::new(248, "one release vintage cannot be overwritten or reinterpreted"));
        }
        let ordered = self.validate_batch(batch)?;
        validate_source_sums(&self.plan.margins, &ordered)?;
        check_proof_budget(&self.plan, &self.retained, &ordered)?;
        // All cardinality, textual context and source consistency checks happen
        // before cloning retained inputs or constructing proof constraints.
        let mut rows = Vec::with_capacity(ordered.len());
        let mut assessments = Vec::with_capacity(ordered.len());
        for input in ordered.values() {
            let reliability = assess_wonder_cell(
                &input.cell, self.plan.context.measure, &input.rules,
            ).map_err(|error| ReleaseError::new(error.code(), error.reason()))?;
            rows.push(ReleaseViewRow {
                key: input.cell.key.clone(),
                source_cell: None,
                count: ReleaseCount::Withheld(CountWithholding::Protection),
                rate: ReleaseRate::Withheld(RateWithholding::CountWithheld),
                reliability: None,
            });
            assessments.push(reliability);
        }
        for key in &self.plan.release_keys {
            let input = ordered[key];
            let CountCell::Observed(value) = input.cell.count else {
                return Err(ReleaseError::new(255, "requested mask includes a protected or unavailable count"));
            };
            if value <= 9 || !matches!(&input.cell.status, CellStatus::Released) {
                return Err(ReleaseError::new(255, "requested mask includes a protected or unavailable count"));
            }
            let index = self.plan.universe.binary_search(key)
                .map_err(|_| invalid("requested mask lost its declared source key"))?;
            rows[index].count = ReleaseCount::Exact(value);
            rows[index].source_cell = Some(input.cell.digest());
            rows[index].reliability = Some(assessments[index].clone());
        }
        let mut proof = CountRelease::default();
        for entry in &self.retained {
            add_proof_cells(&mut proof, entry.inputs.iter(), &entry.rows);
            add_support_constraints(&mut proof, &self.plan, entry.vintage);
            add_large_count_constraints(&mut proof, &self.plan, entry.vintage, entry.inputs.iter());
        }
        add_proof_cells(&mut proof, ordered.values().copied(), &rows);
        add_support_constraints(&mut proof, &self.plan, batch.vintage);
        add_large_count_constraints(&mut proof, &self.plan, batch.vintage, ordered.values().copied());
        if guard_255_back_solve(&proof).is_some() {
            return Err(ReleaseError::new(255,
                "requested view is not proven safe with the complete declared history"));
        }
        for ((row, input), assessment) in rows.iter_mut().zip(ordered.values()).zip(&assessments) {
            row.rate = project_rate(row.count, &input.cell.rate, assessment);
        }
        let inputs: Vec<_> = ordered.values().map(|input| (**input).clone()).collect();
        let rights = joined_rights(self.retained.last().map(|entry| &entry.rights), &inputs);
        let input_digest = digest_inputs(&inputs);
        let proof_digest = digest_proof(&proof)?;
        let mut result = CheckedCountRelease {
            vintage: batch.vintage, plan: self.plan.digest, previous_history: self.digest,
            inputs, rows, rights, input_digest, proof_digest,
            digest: Digest32::blake3(b"uninitialized-release-identity"),
        };
        result.digest = digest_view(&result);
        Ok(result)
    }

    /// Retain a checked preview atomically. A stale preview must be recomputed
    /// against the new complete history; no earlier row is removed or rewritten.
    pub fn retain(&mut self, view: CheckedCountRelease) -> Result<Digest32, ReleaseError> {
        if view.plan != self.plan.digest || view.previous_history != self.digest
            || self.retained.iter().any(|entry| entry.vintage == view.vintage)
        {
            return Err(ReleaseError::new(248, "checked view does not extend this exact immutable history"));
        }
        if self.retained.len() >= MAX_VINTAGES {
            return Err(invalid("retained release history exceeds its bounded vintage count"));
        }
        let mut bytes = b"fdcare:demand-count-release-history-append:v1\0".to_vec();
        bytes.extend_from_slice(self.digest.as_bytes());
        bytes.extend_from_slice(view.digest.as_bytes());
        let digest = Digest32::blake3(&bytes);
        self.retained.push(view);
        self.digest = digest;
        Ok(digest)
    }

    fn validate_batch<'a>(
        &self, batch: ReleaseBatch<'a>,
    ) -> Result<BTreeMap<&'a CellKey, &'a ReleaseInputCell>, ReleaseError> {
        if batch.cells.len() != self.plan.universe.len() {
            return Err(invalid("batch must supply the complete declared source universe"));
        }
        let mut bytes = 0;
        for input in batch.cells {
            account_input(input, &mut bytes)?;
            if input.cell.vintage != batch.vintage
                || input.cell.edition.source != self.plan.context.source_id
                || self.plan.universe.binary_search(&input.cell.key).is_err()
            {
                return Err(invalid("source cell changes the declared vintage, source or support"));
            }
        }
        let mut ordered = BTreeMap::new();
        for input in batch.cells {
            if ordered.insert(&input.cell.key, input).is_some() {
                return Err(invalid("batch repeats a source key and omits another declared cell"));
            }
        }
        Ok(ordered)
    }
}

const fn invalid(reason: &'static str) -> ReleaseError { ReleaseError::new(271, reason) }

fn account_field(field: &str, bytes: &mut usize) -> Result<(), ReleaseError> {
    if field.trim().is_empty() || field.len() > MAX_FIELD_BYTES {
        return Err(invalid("release context is unnamed or oversized"));
    }
    *bytes = bytes.checked_add(field.len()).ok_or_else(|| invalid("release context exceeds its byte bound"))?;
    if *bytes > MAX_CONTEXT_BYTES { return Err(invalid("release context exceeds its byte bound")); }
    Ok(())
}

fn account_key(key: &CellKey, bytes: &mut usize) -> Result<(), ReleaseError> {
    if key.geo.starts_with(AUX_GEO_PREFIX) {
        return Err(invalid("source support uses the reserved proof-only namespace"));
    }
    for field in [&key.geo, &key.period, &key.stratum] { account_field(field, bytes)?; }
    Ok(())
}

fn account_input(input: &ReleaseInputCell, bytes: &mut usize) -> Result<(), ReleaseError> {
    let cell = &input.cell;
    account_key(&cell.key, bytes)?;
    for field in [&cell.edition.source, &cell.edition.edition, &cell.pop_vintage,
        &input.rules.edition.source, &input.rules.edition.edition]
    { account_field(field, bytes)?; }
    if let CodingVersion::Other(field) = &cell.coding { account_field(field, bytes)?; }
    for reason in [
        match &cell.status { CellStatus::NotShown(reason) => Some(reason), _ => None },
        match &cell.rate { RateCell::NotShown(reason) => Some(reason), _ => None },
    ].into_iter().flatten() {
        if let NotShownReason::Other(field) = reason { account_field(field, bytes)?; }
    }
    let rights = &input.rights;
    if rights.disposition.is_excluded() {
        return Err(ReleaseError::new(257, "excluded source cannot supply a checked release view"));
    }
    if [rights.obligations.len(), rights.purposes.len(), rights.export.len(), rights.retention.len()]
        .into_iter().any(|length| length > MAX_RIGHTS_ENTRIES)
    {
        return Err(invalid("source rights exceed their bounded context"));
    }
    for obligation in &rights.obligations {
        if let LicenceObligation::Suppression { rule } = obligation { account_field(rule, bytes)?; }
    }
    for purpose in &rights.purposes {
        if let Purpose::Declared(field) = purpose { account_field(field, bytes)?; }
    }
    Ok(())
}

/// Physical consistency is checked with ORIGINAL source observations before
/// selection hides neighbours. Unknown/withdrawn cells have no invented upper
/// bound; protected cells use the unchanged program interval, never a point.
fn source_bounds(cell: &WonderCell) -> (u128, Option<u128>) {
    match (&cell.status, cell.count) {
        (CellStatus::Released, CountCell::Observed(value)) => (u128::from(value), Some(u128::from(value))),
        (CellStatus::SuppressedBySource | CellStatus::NotShown(NotShownReason::Suppressed),
            CountCell::Suppressed { lo: 0, hi: 9 }) => (0, Some(9)),
        _ => (0, None),
    }
}

fn validate_source_sums(
    margins: &[ReleaseSupportMargin], inputs: &BTreeMap<&CellKey, &ReleaseInputCell>,
) -> Result<(), ReleaseError> {
    for margin in margins {
        let (total_lo, total_hi) = source_bounds(&inputs[&margin.total].cell);
        let mut sum_lo = 0_u128;
        let mut sum_hi = Some(0_u128);
        for key in &margin.members {
            let (lo, hi) = source_bounds(&inputs[key].cell);
            sum_lo += lo; // <= 32 u64 values, safely inside u128.
            sum_hi = sum_hi.zip(hi).map(|(sum, value)| sum + value);
        }
        if total_hi.is_some_and(|hi| hi < sum_lo)
            || sum_hi.is_some_and(|hi| hi < total_lo)
        {
            return Err(ReleaseError::new(723, "original source total contradicts its declared members"));
        }
    }
    Ok(())
}

fn source_is_large(cell: &WonderCell) -> bool {
    matches!(&cell.status, CellStatus::Released)
        && matches!(cell.count, CountCell::Observed(value) if value >= 10)
}

fn check_proof_budget(
    plan: &CountReleasePlan, retained: &[CheckedCountRelease],
    current: &BTreeMap<&CellKey, &ReleaseInputCell>,
) -> Result<(), ReleaseError> {
    // Count before allocating or cloning the proof. A declared key is counted
    // even if an exact offset later removes it from S0's unknown domains.
    let mut variables = plan.universe.len();
    for entry in retained {
        variables += plan.margins.len()
            + 2 * entry.inputs.iter().filter(|input| source_is_large(&input.cell)).count();
    }
    variables += plan.margins.len()
        + 2 * current.values().filter(|input| source_is_large(&input.cell)).count();
    if variables > MAX_PROOF_VARIABLES {
        return Err(ReleaseError::new(255, "complete release history exceeds the bounded proof-variable budget"));
    }
    Ok(())
}

fn add_proof_cells<'a>(
    proof: &mut CountRelease, inputs: impl Iterator<Item = &'a ReleaseInputCell>, rows: &[ReleaseViewRow],
) {
    for (input, row) in inputs.zip(rows) {
        let count = match input.cell.count {
            CountCell::Suppressed { .. } | CountCell::Observed(0..=9) => Some(CountCell::wonder_suppressed()),
            _ => match row.count { ReleaseCount::Exact(value) => Some(CountCell::Observed(value)), _ => None },
        };
        if let Some(count) = count {
            proof.cells.push(ReleasedCell { key: input.cell.key.clone(), vintage: input.cell.vintage, count });
        }
    }
}

fn add_support_constraints(proof: &mut CountRelease, plan: &CountReleasePlan, vintage: Digest32) {
    for (index, margin) in plan.margins.iter().enumerate() {
        let mut bytes = b"fdcare:demand-release-aux:v1\0".to_vec();
        bytes.extend_from_slice(plan.digest.as_bytes());
        bytes.extend_from_slice(vintage.as_bytes());
        bytes.extend_from_slice(&(index as u64).to_le_bytes());
        let auxiliary = CellKey {
            geo: format!("{AUX_GEO_PREFIX}{}", Digest32::blake3(&bytes)),
            period: "proof-only".into(), stratum: "proof-only".into(),
        };
        // T + auxiliary = M and sum(members) + auxiliary = M encode
        // T = sum(members) using S0's positive-coefficient constraints. M is
        // u64::MAX, so every legitimate source count is representable. Each
        // vintage needs its own auxiliary: exact revised offsets remain local.
        // Neither M nor the auxiliary is a source total or an output row.
        proof.margins.push(ReleasedMargin {
            vintage, total: u64::MAX, members: vec![margin.total.clone(), auxiliary.clone()],
        });
        let mut members = margin.members.clone();
        members.push(auxiliary);
        proof.margins.push(ReleasedMargin { vintage, total: u64::MAX, members });
    }
}

fn add_large_count_constraints<'a>(
    proof: &mut CountRelease, plan: &CountReleasePlan, vintage: Digest32,
    inputs: impl Iterator<Item = &'a ReleaseInputCell>,
) {
    for input in inputs.filter(|input| source_is_large(&input.cell)) {
        let mut identity = b"fdcare:demand-release-floor-aux:v1\0".to_vec();
        identity.extend_from_slice(plan.digest.as_bytes());
        identity.extend_from_slice(vintage.as_bytes());
        input.cell.key.encode_canonical(&mut identity);
        identity.push(0);
        let auxiliary_a = CellKey {
            geo: format!("{AUX_GEO_PREFIX}{}", Digest32::blake3(&identity)),
            period: "proof-only".into(), stratum: "proof-only".into(),
        };
        identity.push(1);
        let auxiliary_b = CellKey {
            geo: format!("{AUX_GEO_PREFIX}{}", Digest32::blake3(&identity)),
            period: "proof-only".into(), stratum: "proof-only".into(),
        };
        // An originally released nonsmall cell is known to be >=10 even when
        // its exact count is complementarily withheld. key+A=M, A+B=M-10
        // encode key=10+B without inventing an exact source value. These
        // constraints survive every retained vintage and stay private.
        proof.margins.push(ReleasedMargin {
            vintage, total: u64::MAX,
            members: vec![input.cell.key.clone(), auxiliary_a.clone()],
        });
        proof.margins.push(ReleasedMargin {
            vintage, total: u64::MAX - 10, members: vec![auxiliary_a, auxiliary_b],
        });
    }
}

fn project_rate(count: ReleaseCount, rate: &RateCell, reliability: &CellReliability) -> ReleaseRate {
    if !matches!(count, ReleaseCount::Exact(_)) {
        return ReleaseRate::Withheld(RateWithholding::CountWithheld);
    }
    if matches!(reliability.tag().source_state, ReliabilityState::Unreliable) {
        return ReleaseRate::Withheld(RateWithholding::SourceReliability);
    }
    if !matches!(reliability.tag().source_state, ReliabilityState::Reliable) {
        return ReleaseRate::Withheld(RateWithholding::SourceUnavailable);
    }
    if !matches!(reliability.tag().program_state, ReliabilityState::Reliable) {
        return ReleaseRate::Withheld(RateWithholding::ProgramMinimumDeaths);
    }
    match *rate {
        RateCell::Released { value_per_100k_micros, ci95_lo_micros, ci95_hi_micros } => ReleaseRate::Source {
            value_per_100k_micros, ci95_lo_micros, ci95_hi_micros,
        },
        _ => ReleaseRate::Withheld(RateWithholding::SourceUnavailable),
    }
}

fn joined_rights(previous: Option<&SourceRights>, inputs: &[ReleaseInputCell]) -> SourceRights {
    // Nonempty universe is a constructor invariant. Canonical key order fixes
    // the binary lineage/terms join order, including rights of withheld inputs.
    let mut joined = previous.unwrap_or(&inputs[0].rights).clone();
    for input in inputs.iter().skip(usize::from(previous.is_none())) {
        joined = joined.join(&input.rights);
    }
    joined
}

const fn measure_tag(measure: MortalityMeasure) -> u8 {
    match measure { MortalityMeasure::AllAge => 0, MortalityMeasure::Infant => 1 }
}

fn encode_string(value: &str, out: &mut Vec<u8>) {
    out.extend_from_slice(&(value.len() as u64).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}

fn encode_keys(keys: &[CellKey], out: &mut Vec<u8>) {
    out.extend_from_slice(&(keys.len() as u64).to_le_bytes());
    for key in keys { key.encode_canonical(out); }
}

fn digest_inputs(inputs: &[ReleaseInputCell]) -> Digest32 {
    let mut bytes = b"fdcare:demand-count-release-inputs:v1\0".to_vec();
    bytes.extend_from_slice(&(inputs.len() as u64).to_le_bytes());
    for input in inputs {
        input.cell.encode_canonical(&mut bytes);
        input.rules.edition.encode_canonical(&mut bytes);
        for rule in [input.rules.all_age, input.rules.infant] {
            bytes.push(u8::from(rule.is_some()));
            if let Some(rule) = rule { rule.encode_canonical(&mut bytes); }
        }
        input.rights.encode_canonical(&mut bytes);
    }
    Digest32::blake3(&bytes)
}

fn digest_proof(proof: &CountRelease) -> Result<Digest32, ReleaseError> {
    let mut bytes = b"fdcare:demand-count-release-proof:v1\0".to_vec();
    bytes.extend_from_slice(&(proof.cells.len() as u64).to_le_bytes());
    for cell in &proof.cells {
        cell.key.encode_canonical(&mut bytes);
        bytes.extend_from_slice(cell.vintage.as_bytes());
        cell.count.encode_canonical(&mut bytes)
            .map_err(|_| ReleaseError::new(255, "invalid count in release proof"))?;
    }
    bytes.extend_from_slice(&(proof.margins.len() as u64).to_le_bytes());
    for margin in &proof.margins {
        bytes.extend_from_slice(margin.vintage.as_bytes());
        bytes.extend_from_slice(&margin.total.to_le_bytes());
        encode_keys(&margin.members, &mut bytes);
    }
    Ok(Digest32::blake3(&bytes))
}

fn digest_view(view: &CheckedCountRelease) -> Digest32 {
    let mut bytes = b"fdcare:demand-count-release-view:v1\0".to_vec();
    for digest in [view.vintage, view.plan, view.previous_history, view.input_digest, view.proof_digest] {
        bytes.extend_from_slice(digest.as_bytes());
    }
    bytes.push(0); // DeclaredHistoryChecked, not release authorization.
    bytes.extend_from_slice(&(view.rows.len() as u64).to_le_bytes());
    for row in &view.rows {
        row.key.encode_canonical(&mut bytes);
        bytes.push(u8::from(row.source_cell.is_some()));
        if let Some(digest) = row.source_cell { bytes.extend_from_slice(digest.as_bytes()); }
        bytes.push(u8::from(row.reliability.is_some()));
        if let Some(reliability) = &row.reliability {
            bytes.extend_from_slice(reliability.digest().as_bytes());
        }
        match row.count {
            ReleaseCount::Exact(value) => { bytes.push(0); bytes.extend_from_slice(&value.to_le_bytes()); }
            ReleaseCount::Withheld(reason) => {
                bytes.extend_from_slice(&[1, match reason {
                    CountWithholding::Protection => 0,
                }]);
            }
        }
        match row.rate {
            ReleaseRate::Source { value_per_100k_micros, ci95_lo_micros, ci95_hi_micros } => {
                bytes.push(0);
                for value in [value_per_100k_micros, ci95_lo_micros, ci95_hi_micros] {
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
            }
            ReleaseRate::Withheld(reason) => {
                bytes.extend_from_slice(&[1, match reason {
                    RateWithholding::CountWithheld => 0, RateWithholding::SourceUnavailable => 1,
                    RateWithholding::SourceReliability => 2, RateWithholding::ProgramMinimumDeaths => 3,
                }]);
            }
        }
    }
    view.rights.encode_canonical(&mut bytes);
    Digest32::blake3(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_digest_binds_canonical_count_bytes_and_refuses_a_malformed_suffix() {
        let cell = ReleasedCell {
            key: CellKey { geo: "a".into(), period: "p".into(), stratum: "s".into() },
            vintage: Digest32::blake3(b"v1"),
            count: CountCell::wonder_suppressed(),
        };
        let mut proof = CountRelease { cells: vec![cell.clone()], margins: vec![] };
        let mut expected = b"fdcare:demand-count-release-proof:v1\0".to_vec();
        expected.extend_from_slice(&1_u64.to_le_bytes());
        cell.key.encode_canonical(&mut expected);
        expected.extend_from_slice(cell.vintage.as_bytes());
        expected.extend_from_slice(b"FDSC\x01\x00\x01");
        expected.extend_from_slice(&0_u64.to_le_bytes());
        expected.extend_from_slice(&9_u64.to_le_bytes());
        expected.extend_from_slice(&0_u64.to_le_bytes());
        assert_eq!(digest_proof(&proof), Ok(Digest32::blake3(&expected)));

        proof.cells.push(ReleasedCell {
            count: CountCell::Suppressed { lo: 9, hi: 0 },
            ..cell
        });
        let error = digest_proof(&proof).expect_err("a valid prefix cannot certify a broken proof");
        assert_eq!((error.code(), error.exit_code()), (255, 7));
    }
}
