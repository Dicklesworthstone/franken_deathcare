//! `CELL-CLAIM` persistence and verified claim reads (plan §7.4 `INV-CLAIM-3`, §12.4
//! `RecordKind::ClaimCommit`; BD-058).
//!
//! A committed claim is one `ClaimCommit` record in `CELL-CLAIM` whose CAS body is exactly the
//! claim's `FMT-CLAIM-1` canonical body, so the CAS address *is* the `ClaimId`: there is no second
//! index. A reader holding an id finds the record committed at its anchor, fetches the raw CAS
//! object by that id, re-hashes it, and decodes it through [`Claim::decode_fmt_claim_1`], which
//! re-derives every computed field (a caller-set class, colour, state or label refuses `238`).
//!
//! Writes go only through [`commit_claim`]. At M0 the one writer is the never-shipped Sim seed,
//! through [`seed_week_1_claims`] and [`seed_cooler_probe_claims`]; [`ClaimLedgerView`] reads a
//! dependency-closed anchor and never writes.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fdcare_claim::{
    AbsenceClass, Additivity, AoaStatus, Bound, Claim, ClaimConfidentiality, ClaimDecodeContext,
    ClaimDecodeError, ClaimRefusal, Color, DEFAULT_A2_DECAY_DAYS, DerivedClaimInput,
    EpistemicStatus, EvidenceClass, ExtBy, IntervalKind, KnowledgeState, LeafClaimInput,
    LeafEvidenceSource, MeasurandFamily, Producer, ProvenanceNode, QtySpec, Representation,
    SensitivityTier, Support, SupportUnit, TemporalSupport, TransformSpec, UuTerm, Validity,
};
use fdcare_core::ids::{
    ClaimId, Digest32, MeasurandId, RegisterRef, SiteId, SourceId, SubjectId, TenantId, VintageRef,
    WorldKind, WorldRef,
};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::registry::SourceRow;
use fdcare_core::rights::vintage::{SourcePolicy, source_policy};
use fdcare_core::rights::{DocRef, SourceRights};
use fdcare_core::time::{CivilDate, DcInstant, Interval, RecordRef, TemporalStamp};

use crate::cas::MetadataContract;
use crate::ledger::{
    Anchor, AppendRequest, CellId, CommittedRecord, LedgerReader, LedgerRecord, LedgerRefusal,
    LedgerTraceEvent, LedgerWriter, RecordKind, RecordTime, Store, TraceSink,
};
use crate::tape::CommittedTapeEntry;

/// Time-evidence source of every Sim claim record (the seed records at the tape cut).
pub const CLAIM_CLOCK_SOURCE: &str = "sim-claim-clock";
/// Leaf measurand: a snapshot's age at the week-1 tape cut, in seconds.
pub const MEASURAND_SNAPSHOT_AGE: &str = "tape.snapshot.age_at_cut";
/// Derived measurand: the oldest week-1 snapshot age at the cut, in seconds.
pub const MEASURAND_OLDEST_AGE: &str = "tape.week1.oldest_snapshot_age";
/// Absence measurand: a lane's captures inside its source max-age window ending at the cut.
pub const MEASURAND_WINDOW_CAPTURES: &str = "tape.lane.captures_in_max_age_window";
/// Leaf transform: `cut - captured` read from one authenticated `CELL-TAPE` entry.
pub const TRANSFORM_SNAPSHOT_AGE: &str = "ledger.tape.snapshot-age/v1";
/// Derived transform: the maximum of same-basis, same-vintage snapshot ages (NL-17 enforced).
pub const TRANSFORM_MAX_AGE: &str = "ledger.tape.max-age/v1";
/// Absence transform: count of a lane's `CELL-TAPE` captures in `[cut - max_age, cut]`.
pub const TRANSFORM_WINDOW_COUNT: &str = "ledger.tape.window-count/v1";
/// Tape week every seeded quantity is stated in (NL-17: basis and vintage are the quantity kind).
pub const TAPE_WEEK_VINTAGE: &str = "2026-W01";
/// Upper bound on provenance depth a reader follows (content addressing already forbids cycles).
pub const MAX_PROVENANCE_DEPTH: usize = 64;

const MICROS_PER_SECOND: i64 = 1_000_000;
const MICROS_PER_DAY: i64 = 86_400 * MICROS_PER_SECOND;

/// The registered M0 derivation transforms (`INV-CLAIM-3`: decoders derive from verified
/// transform identities). Leaf transforms carry no derivation parameters.
#[must_use]
pub fn m0_transform(name: &str) -> Option<TransformSpec> {
    match name {
        TRANSFORM_MAX_AGE => Some(TransformSpec {
            enforce_same_basis_vintage: true,
            ..TransformSpec::default()
        }),
        _ => None,
    }
}

fn trace(
    sink: &mut dyn TraceSink,
    world: WorldKind,
    event: &'static str,
    seq: Option<u64>,
    body: Option<Digest32>,
    refusal_code: Option<u16>,
    detail: String,
) {
    sink.emit(LedgerTraceEvent {
        event,
        world,
        cell: CellId::Claim,
        epoch: 1,
        seq,
        digest: None,
        body,
        refusal_code,
        exit_code: None,
        detail,
    });
}

/// Commit one claim to `CELL-CLAIM`: the record body is the canonical `FMT-CLAIM-1` body, so the
/// record's CAS digest equals the claim id.
pub fn commit_claim<S: Store>(
    store: &mut S,
    writer: &mut LedgerWriter,
    claim: &Claim,
    deps: Vec<(CellId, u64)>,
    recorded: RecordTime,
    sink: &mut dyn TraceSink,
) -> Result<CommittedRecord, LedgerRefusal> {
    let world = claim.world().kind();
    let committed = writer.append(
        store,
        AppendRequest {
            world,
            kind: RecordKind::ClaimCommit,
            body_bytes: claim.canonical_body_bytes(),
            deps,
            recorded,
            metadata: MetadataContract::non_personal(),
            expected_seq: None,
        },
        sink,
    )?;
    if committed.record.body != claim.id().as_digest() {
        return Err(LedgerRefusal::DigestMismatch {
            cell: CellId::Claim,
            detail: format!(
                "committed body {} is not claim {}",
                committed.record.body,
                claim.id().as_digest()
            ),
            quarantined: false,
        });
    }
    trace(
        sink,
        world,
        "claim_commit",
        Some(committed.record.seq),
        Some(committed.record.body),
        None,
        format!("measurand={}", claim.measurand().as_str()),
    );
    Ok(committed)
}

/// Why a claim id did not read back as a verified [`Claim`].
#[derive(Clone, Debug, PartialEq)]
pub enum ClaimReadError {
    /// No `ClaimCommit` record with this id is committed at the anchor.
    NotCommitted(ClaimId),
    /// The CAS object under the id is missing or is not exactly the claim body (`235`).
    Body {
        /// The claim id.
        id: ClaimId,
        /// What failed.
        detail: String,
    },
    /// The body did not decode to a verified claim.
    Decode {
        /// The claim id.
        id: ClaimId,
        /// The decoder's refusal.
        error: ClaimDecodeError,
    },
}

impl ClaimReadError {
    /// The stable refusal code: `346` unknown id, `235` body, `232` an unresolved reference,
    /// `238` a malformed, forged or non-invertible body, or the re-derivation's own code.
    #[must_use]
    pub fn code(&self) -> u16 {
        match self {
            Self::NotCommitted(_) => 346,
            Self::Body { .. } => 235,
            Self::Decode { error, .. } => match error {
                ClaimDecodeError::Refused(r) => r.code(),
                ClaimDecodeError::Unresolved { .. } => 232,
                ClaimDecodeError::NotInvertible { .. } => 238,
            },
        }
    }

    /// The field a decode refusal names, if any.
    #[must_use]
    pub fn field(&self) -> Option<&str> {
        match self {
            Self::Decode {
                error: ClaimDecodeError::Refused(r),
                ..
            } => r.field(),
            Self::Decode {
                error: ClaimDecodeError::NotInvertible { field, .. },
                ..
            } => Some(field),
            _ => None,
        }
    }
}

impl fmt::Display for ClaimReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotCommitted(id) => {
                write!(f, "no claim {} is committed at this anchor", id.as_digest())
            }
            Self::Body { id, detail } => write!(f, "claim {}: {detail}", id.as_digest()),
            Self::Decode { id, error } => write!(f, "claim {}: {error}", id.as_digest()),
        }
    }
}

/// The claims committed in `CELL-CLAIM` at one dependency-closed anchor.
#[derive(Clone, Debug)]
pub struct ClaimLedgerView {
    world: WorldKind,
    anchor: Anchor,
    claims: BTreeMap<ClaimId, LedgerRecord>,
    registers: BTreeSet<CellId>,
}

impl ClaimLedgerView {
    /// Snapshot a closed anchor over `cells` and index the committed `ClaimCommit` records.
    /// Every anchored cell other than `CELL-CLAIM` is an authenticated register: its chain and
    /// MAC'd head verified while the anchor was taken.
    pub fn open<S: Store>(
        store: &mut S,
        world: WorldKind,
        cells: &[CellId],
        sink: &mut dyn TraceSink,
    ) -> Result<Self, LedgerRefusal> {
        let reader = LedgerReader::new(world);
        let anchor = reader.snapshot_closed_anchor(store, cells, sink)?;
        let mut claims = BTreeMap::new();
        if anchor.hwm(CellId::Claim).is_some() {
            for record in reader.read_at_anchor(store, CellId::Claim, &anchor, sink)? {
                if record.kind == RecordKind::ClaimCommit {
                    claims.insert(ClaimId::from_digest(record.body), record);
                }
            }
        }
        let registers = anchor
            .0
            .iter()
            .map(|(cell, _, _)| *cell)
            .filter(|cell| *cell != CellId::Claim)
            .collect();
        Ok(Self {
            world,
            anchor,
            claims,
            registers,
        })
    }

    /// The anchor the view was read at.
    #[must_use]
    pub const fn anchor(&self) -> &Anchor {
        &self.anchor
    }

    /// Committed claim ids, in id order.
    pub fn ids(&self) -> impl Iterator<Item = ClaimId> + '_ {
        self.claims.keys().copied()
    }

    /// The `ClaimCommit` record of a committed claim.
    #[must_use]
    pub fn record(&self, id: ClaimId) -> Option<&LedgerRecord> {
        self.claims.get(&id)
    }

    /// Whether `cell` is an authenticated register at this anchor.
    #[must_use]
    pub fn is_register(&self, cell: CellId) -> bool {
        self.registers.contains(&cell)
    }

    /// Read and verify one committed claim: committed at the anchor, raw CAS bytes hash to the
    /// id, and the body re-derives (parents are read the same way, recursively).
    pub fn read<S: Store>(&self, store: &S, id: ClaimId) -> Result<Claim, ClaimReadError> {
        let ctx = LedgerClaimContext {
            store,
            view: self,
            depth: Cell::new(0),
            decoded: RefCell::new(BTreeMap::new()),
        };
        ctx.read(id)
    }
}

/// Decode context backed by one anchored view: verified registers, the M0 transform table, and
/// parents read from `CELL-CLAIM`.
struct LedgerClaimContext<'a, S: Store> {
    store: &'a S,
    view: &'a ClaimLedgerView,
    depth: Cell<usize>,
    decoded: RefCell<BTreeMap<ClaimId, Claim>>,
}

impl<S: Store> LedgerClaimContext<'_, S> {
    fn read(&self, id: ClaimId) -> Result<Claim, ClaimReadError> {
        if let Some(claim) = self.decoded.borrow().get(&id) {
            return Ok(claim.clone());
        }
        if !self.view.claims.contains_key(&id) {
            return Err(ClaimReadError::NotCommitted(id));
        }
        let digest = id.as_digest();
        let body = self
            .store
            .read_cas_object(self.view.world, digest)
            .map_err(|e| ClaimReadError::Body {
                id,
                detail: e.to_string(),
            })?
            .ok_or_else(|| ClaimReadError::Body {
                id,
                detail: "CAS object is missing".to_owned(),
            })?;
        let actual = Digest32::blake3(&body);
        if actual != digest {
            return Err(ClaimReadError::Body {
                id,
                detail: format!("stored bytes hash to {actual}, not the claim id"),
            });
        }
        if self.depth.get() >= MAX_PROVENANCE_DEPTH {
            return Err(ClaimReadError::Decode {
                id,
                error: ClaimDecodeError::Unresolved {
                    what: "parent claim",
                    reference: format!("provenance deeper than {MAX_PROVENANCE_DEPTH}"),
                },
            });
        }
        self.depth.set(self.depth.get() + 1);
        let decoded = Claim::decode_fmt_claim_1(&body, self);
        self.depth.set(self.depth.get() - 1);
        let claim = decoded.map_err(|error| ClaimReadError::Decode { id, error })?;
        self.decoded.borrow_mut().insert(id, claim.clone());
        Ok(claim)
    }
}

impl<S: Store> ClaimDecodeContext for LedgerClaimContext<'_, S> {
    fn leaf_source(
        &self,
        producer: &Producer,
        _provenance: &ProvenanceNode,
    ) -> Result<LeafEvidenceSource, ClaimDecodeError> {
        if let Producer::Register(register) = producer
            && let Ok(cell) = CellId::parse(register.as_str())
            && cell.canonical_id() == register.as_str()
            && self.view.is_register(cell)
        {
            return Ok(LeafEvidenceSource::AuthenticatedRegisterLog);
        }
        Err(ClaimDecodeError::Unresolved {
            what: "leaf producer",
            reference: format!("{producer:?} is not an authenticated register at this anchor"),
        })
    }

    fn transform(&self, transform: &str) -> Result<TransformSpec, ClaimDecodeError> {
        m0_transform(transform).ok_or_else(|| ClaimDecodeError::Unresolved {
            what: "transform",
            reference: transform.to_owned(),
        })
    }

    fn parent(&self, id: ClaimId) -> Result<Claim, ClaimDecodeError> {
        self.read(id).map_err(|e| ClaimDecodeError::Unresolved {
            what: "parent claim",
            reference: e.to_string(),
        })
    }
}

/// Why the week-1 claims could not be seeded.
#[derive(Debug)]
pub enum ClaimSeedError {
    /// The ledger refused a read or an append.
    Ledger(LedgerRefusal),
    /// Derivation refused.
    Refused(ClaimRefusal),
    /// The inputs cannot support the claims (empty tape, no stale lane, a failed self-check).
    Invalid(String),
}

impl fmt::Display for ClaimSeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ledger(e) => write!(f, "{e}"),
            Self::Refused(r) => write!(f, "FDCARE-REF-{} {}", r.code(), r.detail()),
            Self::Invalid(s) => f.write_str(s),
        }
    }
}

impl From<LedgerRefusal> for ClaimSeedError {
    fn from(e: LedgerRefusal) -> Self {
        Self::Ledger(e)
    }
}

impl From<ClaimRefusal> for ClaimSeedError {
    fn from(r: ClaimRefusal) -> Self {
        Self::Refused(r)
    }
}

fn invalid(e: impl fmt::Display) -> ClaimSeedError {
    ClaimSeedError::Invalid(e.to_string())
}

/// What one seeded claim is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeededRole {
    /// A snapshot-age leaf over one tape entry.
    Leaf,
    /// The oldest-age claim derived from every leaf.
    Derived,
    /// An A2 none-found claim for a lane with no capture in its max-age window.
    Absence,
    /// A copy of an absence body with its colour byte raised: committed to show reads refuse it.
    Forged,
}

/// One committed seed claim.
#[derive(Clone, Debug)]
pub struct SeededClaim {
    /// The claim id (the record's CAS address).
    pub id: ClaimId,
    /// Its `CELL-CLAIM` sequence.
    pub seq: u64,
    /// What it is.
    pub role: SeededRole,
    /// The §10.4 lane a leaf or absence claim is about.
    pub lane: Option<String>,
}

/// A tape lane no admitted R6 source policy resolves, so no claim was derived from it.
#[derive(Clone, Debug)]
pub struct SkippedLane {
    /// The lane slug.
    pub lane: String,
    /// The R6 row whose policy refused, if one is specific to the lane.
    pub source: Option<String>,
    /// The policy refusal code (`265` licensed adapter required, `250` no admitted policy).
    pub code: u16,
    /// The policy's reason.
    pub detail: String,
}

/// Everything [`seed_week_1_claims`] committed and skipped.
#[derive(Clone, Debug, Default)]
pub struct WeekOneClaims {
    /// Committed claims in `CELL-CLAIM` order.
    pub claims: Vec<SeededClaim>,
    /// Tape lanes without an admitted source policy.
    pub skipped: Vec<SkippedLane>,
}

impl WeekOneClaims {
    /// The first committed claim with `role`.
    #[must_use]
    pub fn first(&self, role: SeededRole) -> Option<&SeededClaim> {
        self.claims.iter().find(|c| c.role == role)
    }
}

/// One tape entry joined to the admitted R6 rows whose source policy resolves it.
struct LaneSource<'a> {
    entry: &'a CommittedTapeEntry,
    policies: Vec<(&'a SourceRow, SourcePolicy)>,
    max_age_us: i64,
}

impl LaneSource<'_> {
    fn rights(&self) -> fdcare_core::rights::SourceRights {
        let e = &self.entry.entry;
        let mut out = self.policies[0].1.rights(e.content_digest, e.terms_digest);
        for (_, policy) in &self.policies[1..] {
            out = out.join(&policy.rights(e.content_digest, e.terms_digest));
        }
        out
    }

    fn doc_refs(&self) -> Result<Vec<DocRef>, ClaimSeedError> {
        let e = &self.entry.entry;
        let as_of = CivilDate::from_unix_days(e.captured.as_micros().div_euclid(MICROS_PER_DAY))
            .map_err(invalid)?;
        self.policies
            .iter()
            .map(|(row, policy)| {
                Ok(DocRef::new(
                    e.snapshot.as_str(),
                    SourceId::mint(&row.id).map_err(invalid)?,
                    e.content_digest,
                    as_of,
                    policy.licence_lane,
                ))
            })
            .collect()
    }

    fn confidentiality(&self) -> ClaimConfidentiality {
        ClaimConfidentiality::new(
            self.rights(),
            BTreeSet::new(),
            SensitivityTier::Public,
            BTreeSet::new(),
        )
    }
}

/// Resolve each tape entry's R6 rows: admitted `sources.toml` rows whose `source_policy` for the
/// entry's lane names the entry's source slug. Lanes nothing resolves are reported, never claimed.
fn resolve_lanes<'a>(
    tape: &'a [CommittedTapeEntry],
    sources: &'a [SourceRow],
) -> (Vec<LaneSource<'a>>, Vec<SkippedLane>) {
    let mut resolved = Vec::new();
    let mut skipped = Vec::new();
    for entry in tape {
        let lane = entry.entry.lane.as_str();
        let mut policies = Vec::new();
        let mut specific = None;
        for row in sources.iter().filter(|r| r.disposition == "Admitted") {
            match source_policy(&row.id, lane) {
                Ok(policy) if policy.source_slug == entry.entry.source.as_str() => {
                    policies.push((row, policy));
                }
                Ok(_) => {}
                Err(e) if e.code() != 250 && specific.is_none() => {
                    specific = Some((row.id.clone(), e.code(), e.to_string()));
                }
                Err(_) => {}
            }
        }
        if policies.is_empty() {
            let (source, code, detail) = specific.map_or_else(
                || {
                    (
                        None,
                        250,
                        "no admitted registries/sources.toml row has a source policy for this lane"
                            .to_owned(),
                    )
                },
                |(id, code, detail)| (Some(id), code, detail),
            );
            skipped.push(SkippedLane {
                lane: lane.to_owned(),
                source,
                code,
                detail,
            });
            continue;
        }
        let max_age = policies
            .iter()
            .map(|(_, p)| p.max_age_seconds)
            .min()
            .unwrap_or(0);
        resolved.push(LaneSource {
            entry,
            policies,
            max_age_us: i64::try_from(max_age)
                .unwrap_or(i64::MAX)
                .saturating_mul(MICROS_PER_SECOND),
        });
    }
    (resolved, skipped)
}

/// Seconds of an exact microsecond span (spans here are < 2^53 µs, so exact in `f64`).
fn seconds(us: i64) -> f64 {
    us as f64 / 1e6
}

fn duration_qty(basis: &str) -> QtySpec {
    QtySpec::new("duration", "s", basis, TAPE_WEEK_VINTAGE)
}

fn point(value: f64) -> Representation {
    Representation::Interval {
        lo: Bound::Finite(value),
        hi: Bound::Finite(value),
        kind: IntervalKind::Enclosure,
    }
}

fn recorded_at(cut: DcInstant) -> Result<RecordTime, LedgerRefusal> {
    RecordTime::new(cut.as_micros(), CLAIM_CLOCK_SOURCE, 0)
}

/// Derive and commit the week-1 claims from the committed §10.4 tape (BD-058 Sim seed).
///
/// * one `Measured`/`Known` leaf per tape entry an admitted R6 row resolves: the snapshot's age at
///   the tape cut (the latest capture), with that row's source policy rights and `DocRef`s;
/// * one `Derived` claim: the oldest of those ages, whose flip margin names the lane furthest
///   past its source max age;
/// * one `A2SensitiveNoneFound` claim per lane with no capture inside its max-age window ending
///   at the cut (the exhaustive tape read is the probe, so `q = q_min = 10000`);
/// * one forged copy of the first absence body with its colour raised from the derived value,
///   committed raw so reads can show the decoder refusing it (`238`).
pub fn seed_week_1_claims<S: Store>(
    store: &mut S,
    world: &WorldRef,
    tape: &[CommittedTapeEntry],
    sources: &[SourceRow],
    sink: &mut dyn TraceSink,
) -> Result<WeekOneClaims, ClaimSeedError> {
    let cut = tape
        .iter()
        .map(|c| c.entry.captured)
        .max()
        .ok_or_else(|| invalid("the week-1 tape has no committed entries"))?;
    let tape_head = tape.iter().map(|c| c.seq).max().unwrap_or(0);
    let (lanes, skipped) = resolve_lanes(tape, sources);
    if lanes.is_empty() {
        return Err(invalid("no tape lane resolves to an admitted source policy"));
    }
    let kind = world.kind();
    let mut writer = LedgerWriter::open(store, kind, CellId::Claim, 1, sink)?;
    let mut out = WeekOneClaims {
        claims: Vec::new(),
        skipped,
    };
    for skip in &out.skipped {
        trace(
            sink,
            kind,
            "claim_lane_skipped",
            None,
            None,
            Some(skip.code),
            format!("lane={}", skip.lane),
        );
    }
    let at_cut = Interval::new(cut, cut).map_err(invalid)?;
    let week = Validity::new(cut, cut, AoaStatus::Inside, "tape-week-1");
    let claim_register = RegisterRef::mint(CellId::Claim.canonical_id()).map_err(invalid)?;
    let tape_register = RegisterRef::mint(CellId::Tape.canonical_id()).map_err(invalid)?;

    let mut leaves = Vec::with_capacity(lanes.len());
    for lane in &lanes {
        let e = &lane.entry.entry;
        let age_us = cut.as_micros() - e.captured.as_micros();
        let provenance = ProvenanceNode {
            input_set_digest: Some(e.manifest_digest),
            ..ProvenanceNode::leaf(TRANSFORM_SNAPSHOT_AGE, vec![], lane.doc_refs()?)
        };
        let claim = Claim::derive_leaf(LeafClaimInput {
            world: world.clone(),
            subject: SubjectId::manifest_from_members(&[e.manifest_digest]).map_err(invalid)?,
            measurand: MeasurandId::mint(MEASURAND_SNAPSHOT_AGE).map_err(invalid)?,
            family: MeasurandFamily::World,
            qty: duration_qty("tape-cut-minus-capture"),
            support: Support::new(SupportUnit::NonSpatial, TemporalSupport::Instant, None),
            additivity: Additivity::NonAdditive { rule: None },
            repr: point(seconds(age_us)),
            epistemic: EpistemicStatus::KnownKnown,
            source_kind: LeafEvidenceSource::AuthenticatedRegisterLog,
            absence: None,
            uu: None,
            validity: Validity::new(cut, cut, AoaStatus::Inside, e.lane.as_str()),
            provenance,
            confidentiality: lane.confidentiality(),
            producer: Producer::Register(tape_register.clone()),
            forecast: None,
            time: TemporalStamp {
                valid: at_cut,
                collected: Some(e.captured),
                available: cut,
                recorded: RecordRef::new(
                    CellId::Tape.canonical_id(),
                    lane.entry.seq,
                    e.captured,
                    None,
                )
                .map_err(invalid)?,
                vintage: Some(e.vintage.clone()),
            },
            determinism: DeterminismClass::Exact,
            supersedes: None,
        })?;
        let committed = commit_claim(
            store,
            &mut writer,
            &claim,
            vec![(CellId::Tape, lane.entry.seq)],
            recorded_at(cut)?,
            sink,
        )?;
        out.claims.push(SeededClaim {
            id: claim.id(),
            seq: committed.record.seq,
            role: SeededRole::Leaf,
            lane: Some(e.lane.as_str().to_owned()),
        });
        leaves.push((claim, committed.record.seq, lane, age_us));
    }

    // The oldest age, and the lane furthest past (or closest to) its own source max age.
    let oldest_us = leaves.iter().map(|l| l.3).max().unwrap_or(0);
    let (_, _, binding, binding_age) = leaves
        .iter()
        .max_by_key(|l| (l.3 - l.2.max_age_us, l.2.entry.seq))
        .ok_or_else(|| invalid("no leaf claims"))?;
    let over_us = binding_age - binding.max_age_us;
    let binding_lane = binding.entry.entry.lane.as_str();
    let margin_description = if over_us > 0 {
        format!(
            "lane {binding_lane} is {} s past its {} s source max age at the cut; the week-1 \
             freshness call flips only with a {binding_lane} capture at or after unix {} s",
            over_us / MICROS_PER_SECOND,
            binding.max_age_us / MICROS_PER_SECOND,
            (cut.as_micros() - binding.max_age_us) / MICROS_PER_SECOND,
        )
    } else {
        format!(
            "every lane is within its source max age at the cut; lane {binding_lane} flips stale \
             after {} more s without a new capture",
            -over_us / MICROS_PER_SECOND
        )
    };
    // `derive` folds its parents in id order whatever order they arrive in; sorting here only
    // keeps the seed's own iteration deterministic.
    let mut parents: Vec<&Claim> = leaves.iter().map(|l| &l.0).collect();
    parents.sort_by_key(|c| c.id());
    let manifests: Vec<Digest32> = lanes.iter().map(|l| l.entry.entry.manifest_digest).collect();
    let derived = Claim::derive(
        DerivedClaimInput {
            world: world.clone(),
            subject: SubjectId::manifest_from_members(&manifests).map_err(invalid)?,
            measurand: MeasurandId::mint(MEASURAND_OLDEST_AGE).map_err(invalid)?,
            family: MeasurandFamily::World,
            qty: duration_qty("tape-cut-minus-capture"),
            support: Support::new(SupportUnit::NonSpatial, TemporalSupport::Instant, None),
            additivity: Additivity::NonAdditive { rule: None },
            repr: point(seconds(oldest_us)),
            epistemic: EpistemicStatus::KnownKnown,
            absence: None,
            uu: Some(UuTerm::FlipMargin { margin_description }),
            validity: week.clone(),
            provenance: ProvenanceNode::derived(vec![], TRANSFORM_MAX_AGE, vec![], vec![], false),
            producer: Producer::Register(claim_register.clone()),
            forecast: None,
            time: TemporalStamp {
                valid: at_cut,
                collected: None,
                available: cut,
                recorded: RecordRef::new(
                    CellId::Claim.canonical_id(),
                    leaves.len() as u64,
                    cut,
                    None,
                )
                .map_err(invalid)?,
                vintage: None,
            },
            determinism: DeterminismClass::Exact,
            supersedes: None,
            renderer: None,
            declared_fallback: false,
            enforce_same_basis_vintage: true,
            extra_confidentiality: None,
            transform_evidence_cap: None,
        },
        &parents,
    )?;
    let deps = leaves.iter().map(|l| (CellId::Claim, l.1)).collect();
    let committed = commit_claim(store, &mut writer, &derived, deps, recorded_at(cut)?, sink)?;
    if committed.record.seq != leaves.len() as u64 {
        return Err(invalid("derived claim's recorded position is not its CELL-CLAIM seq"));
    }
    out.claims.push(SeededClaim {
        id: derived.id(),
        seq: committed.record.seq,
        role: SeededRole::Derived,
        lane: None,
    });

    // A2 none-found: lanes with no capture in [cut - max_age, cut] (an exhaustive tape read).
    let mut first_absence = None;
    let mut seen = BTreeSet::new();
    for lane in &lanes {
        let slug = lane.entry.entry.lane.as_str();
        if !seen.insert(slug) {
            continue;
        }
        let window_lo = cut.as_micros().saturating_sub(lane.max_age_us);
        let in_window = tape
            .iter()
            .filter(|c| c.entry.lane.as_str() == slug && c.entry.captured.as_micros() >= window_lo)
            .count();
        if in_window > 0 {
            continue;
        }
        let window =
            Interval::new(DcInstant::from_micros(window_lo), cut).map_err(invalid)?;
        let mut members: Vec<Digest32> = lanes
            .iter()
            .filter(|l| l.entry.entry.lane.as_str() == slug)
            .map(|l| l.entry.entry.manifest_digest)
            .collect();
        members.sort();
        let absence = Claim::derive_leaf(LeafClaimInput {
            world: world.clone(),
            subject: SubjectId::manifest_from_members(&members).map_err(invalid)?,
            measurand: MeasurandId::mint(MEASURAND_WINDOW_CAPTURES).map_err(invalid)?,
            family: MeasurandFamily::World,
            qty: QtySpec::new("count", "1", "tape-captures-in-max-age-window", TAPE_WEEK_VINTAGE),
            support: Support::new(SupportUnit::NonSpatial, TemporalSupport::Instant, None),
            additivity: Additivity::Extensive { by: ExtBy::Count },
            repr: point(0.0),
            epistemic: EpistemicStatus::KnownKnown,
            source_kind: LeafEvidenceSource::AuthenticatedRegisterLog,
            absence: Some(AbsenceClass::A2SensitiveNoneFound {
                q_bps: 10_000,
                q_min_bps: 10_000,
                observed_at: cut,
                decay_days: DEFAULT_A2_DECAY_DAYS,
                register_events_since: 0,
                within_extent: true,
            }),
            uu: None,
            validity: Validity::new(cut, cut, AoaStatus::Inside, slug),
            provenance: ProvenanceNode {
                input_set_digest: Some(lane.entry.entry.manifest_digest),
                ..ProvenanceNode::leaf(TRANSFORM_WINDOW_COUNT, vec![], lane.doc_refs()?)
            },
            confidentiality: lane.confidentiality(),
            producer: Producer::Register(tape_register.clone()),
            forecast: None,
            time: TemporalStamp {
                valid: window,
                collected: Some(cut),
                available: cut,
                recorded: RecordRef::new(CellId::Tape.canonical_id(), tape_head, cut, None)
                    .map_err(invalid)?,
                vintage: Some(lane.entry.entry.vintage.clone()),
            },
            determinism: DeterminismClass::Exact,
            supersedes: None,
        })?;
        let committed = commit_claim(
            store,
            &mut writer,
            &absence,
            vec![(CellId::Tape, tape_head)],
            recorded_at(cut)?,
            sink,
        )?;
        out.claims.push(SeededClaim {
            id: absence.id(),
            seq: committed.record.seq,
            role: SeededRole::Absence,
            lane: Some(slug.to_owned()),
        });
        if first_absence.is_none() {
            first_absence = Some((absence, committed.record.seq));
        }
    }
    let (absence, absence_seq) = first_absence.ok_or_else(|| {
        invalid("no tape lane lacks a capture in its max-age window; no absence claim to seed")
    })?;

    // The forged copy: the absence body with its colour byte raised to Green.
    let forged_body = forge_colour(&absence, Color::Green)?;
    let forged = writer.append(
        store,
        AppendRequest {
            world: kind,
            kind: RecordKind::ClaimCommit,
            body_bytes: forged_body,
            deps: vec![(CellId::Claim, absence_seq)],
            recorded: recorded_at(cut)?,
            metadata: MetadataContract::non_personal(),
            expected_seq: None,
        },
        sink,
    )?;
    trace(
        sink,
        kind,
        "claim_forged_fixture",
        Some(forged.record.seq),
        Some(forged.record.body),
        Some(238),
        "colour byte raised on a copy of the first absence body".to_owned(),
    );
    out.claims.push(SeededClaim {
        id: ClaimId::from_digest(forged.record.body),
        seq: forged.record.seq,
        role: SeededRole::Forged,
        lane: None,
    });
    writer.close(store)?;
    Ok(out)
}

fn evidence_tag(e: EvidenceClass) -> Option<u8> {
    match e {
        EvidenceClass::Measured => Some(0),
        EvidenceClass::Derived => Some(1),
        _ => None,
    }
}

fn state_tag(s: KnowledgeState) -> Option<u8> {
    match s {
        KnowledgeState::Known => Some(0),
        KnowledgeState::Estimated => Some(1),
        _ => None,
    }
}

/// Copy `claim`'s body with its colour byte set to `colour`, locating the byte by the unique
/// `epistemic ‖ evidence ‖ colour ‖ state` run, and check the decoder refuses it `238` on colour.
fn forge_colour(claim: &Claim, colour: Color) -> Result<Vec<u8>, ClaimSeedError> {
    let mut body = claim.canonical_body_bytes();
    let mut run = claim.epistemic().tag().to_vec();
    run.push(evidence_tag(claim.evidence()).ok_or_else(|| invalid("unexpected evidence class"))?);
    run.push(claim.color().tag());
    run.push(state_tag(claim.state()).ok_or_else(|| invalid("unexpected knowledge state"))?);
    let hits: Vec<usize> = body
        .windows(run.len())
        .enumerate()
        .filter(|(_, w)| *w == run.as_slice())
        .map(|(i, _)| i)
        .collect();
    let [at] = hits.as_slice() else {
        return Err(invalid("computed-field run is not unique in the body"));
    };
    body[at + run.len() - 2] = colour.tag();

    struct Verify;
    impl ClaimDecodeContext for Verify {
        fn leaf_source(
            &self,
            _: &Producer,
            _: &ProvenanceNode,
        ) -> Result<LeafEvidenceSource, ClaimDecodeError> {
            Ok(LeafEvidenceSource::AuthenticatedRegisterLog)
        }
    }
    match Claim::decode_fmt_claim_1(&body, &Verify) {
        Err(ClaimDecodeError::Refused(r)) if r.code() == 238 && r.field() == Some("color") => {
            Ok(body)
        }
        other => Err(invalid(format!(
            "forged body did not refuse 238 on colour: {:?}",
            other.map(|c| c.id())
        ))),
    }
}

/// Measurand of the Sim cooler-probe readings [`seed_cooler_probe_claims`] commits.
pub const MEASURAND_COOLER_TEMP: &str = "cooler-temp";

/// One Sim cooler-probe display: its `CELL-SITE` witness body and the enclosure it reads as.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoolerProbe {
    /// Probe name inside the witness body.
    pub probe: &'static str,
    /// The witness body appended to `CELL-SITE`.
    pub witness: &'static [u8],
    /// Unit of the display.
    pub unit: &'static str,
    /// Lower and upper bound of the displayed reading at its resolution.
    pub bounds: (f64, f64),
}

/// The two Sim readings at site S-10, either side of the plan's 40 degF holding boundary (§8.4).
/// P-1 shows 40.0 degF at 0.25 degF resolution; both bounds are exact binary fractions. P-2 shows
/// 4.4 degC at 0.1 degC resolution, the [4.35, 4.45] degC fixture whose `f64` bounds are not exact
/// and which straddles 40 degF. Sim only; they name no real site or instrument.
pub const COOLER_PROBES: [CoolerProbe; 2] = [
    CoolerProbe {
        probe: "P-1",
        witness: b"fdcare.sim.cooler-probe/1\nsite=S-10\nprobe=P-1\ndisplay=40.0 degF\nresolution=0.25 degF\n",
        unit: "degF",
        bounds: (39.75, 40.25),
    },
    CoolerProbe {
        probe: "P-2",
        witness: b"fdcare.sim.cooler-probe/1\nsite=S-10\nprobe=P-2\ndisplay=4.4 degC\nresolution=0.1 degC\n",
        unit: "degC",
        bounds: (4.35, 4.45),
    },
];

/// A committed cooler-probe claim and the `CELL-SITE` record it was read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProbeClaim {
    /// The probe the reading came from.
    pub probe: &'static str,
    /// The claim id (the record's CAS address).
    pub id: ClaimId,
    /// The `CELL-SITE` sequence of the witnessed display.
    pub witness_seq: u64,
}

/// Commit the Sim cooler-probe readings [`COOLER_PROBES`] (BD-058): a `Witness` record of each
/// display in `CELL-SITE`, then one leaf claim per display in `CELL-CLAIM` read from that register:
/// `cooler-temp`, a temperature in the display's unit on a `calibrated_probe` basis, the displayed
/// enclosure, tenant-confidential to `tenant`. They are the subjects `units map` converts, since no
/// week-1 tape claim has a unit a registered constant converts.
///
/// The partition must provision `CELL-SITE` and `CELL-CLAIM` and hold neither yet.
pub fn seed_cooler_probe_claims<S: Store>(
    store: &mut S,
    world: &WorldRef,
    tenant: &TenantId,
    at: DcInstant,
    sink: &mut dyn TraceSink,
) -> Result<Vec<ProbeClaim>, ClaimSeedError> {
    let kind = world.kind();
    let recorded = recorded_at(at)?;
    let mut site = LedgerWriter::open(store, kind, CellId::Site, 1, sink)?;
    let mut witnesses = Vec::with_capacity(COOLER_PROBES.len());
    for probe in &COOLER_PROBES {
        let request = AppendRequest {
            world: kind,
            kind: RecordKind::Witness,
            body_bytes: probe.witness.to_vec(),
            deps: vec![],
            recorded: recorded.clone(),
            metadata: MetadataContract::non_personal(),
            expected_seq: None,
        };
        witnesses.push((probe, site.append(store, request, sink)?.record));
    }
    site.close(store)?;
    let vintage = VintageRef::mint("sim-cooler-probe-v1").map_err(invalid)?;
    let register = RegisterRef::mint(CellId::Site.canonical_id()).map_err(invalid)?;
    let terms = Digest32::blake3(b"fdcare Sim cooler-probe terms");
    let mut writer = LedgerWriter::open(store, kind, CellId::Claim, 1, sink)?;
    let mut out = Vec::with_capacity(witnesses.len());
    for (probe, witness) in witnesses {
        let (lo, hi) = probe.bounds;
        let claim = Claim::derive_leaf(LeafClaimInput {
            world: world.clone(),
            subject: SubjectId::Manifest(witness.body),
            measurand: MeasurandId::mint(MEASURAND_COOLER_TEMP).map_err(invalid)?,
            family: MeasurandFamily::World,
            qty: QtySpec::new(
                "temperature",
                probe.unit,
                "calibrated_probe",
                vintage.as_str(),
            ),
            support: Support::new(
                SupportUnit::Site(SiteId::mint(10)),
                TemporalSupport::Instant,
                None,
            ),
            additivity: Additivity::NonAdditive { rule: None },
            repr: Representation::Interval {
                lo: Bound::Finite(lo),
                hi: Bound::Finite(hi),
                kind: IntervalKind::Enclosure,
            },
            epistemic: EpistemicStatus::KnownKnown,
            source_kind: LeafEvidenceSource::AuthenticatedRegisterLog,
            absence: None,
            uu: None,
            validity: Validity::new(at, at, AoaStatus::Inside, "cooler-probe"),
            provenance: ProvenanceNode {
                input_set_digest: Some(witness.body),
                ..ProvenanceNode::leaf("sim.cooler-probe/v1", vec![], vec![])
            },
            confidentiality: ClaimConfidentiality::new(
                SourceRights::public_core(witness.body, terms),
                BTreeSet::from([tenant.clone()]),
                SensitivityTier::Tenant,
                BTreeSet::new(),
            ),
            producer: Producer::Register(register.clone()),
            forecast: None,
            time: TemporalStamp {
                valid: Interval::new(at, at).map_err(invalid)?,
                collected: Some(at),
                available: at,
                recorded: RecordRef::new(CellId::Site.canonical_id(), witness.seq, at, None)
                    .map_err(invalid)?,
                vintage: Some(vintage.clone()),
            },
            determinism: DeterminismClass::Exact,
            supersedes: None,
        })?;
        let deps = vec![(CellId::Site, witness.seq)];
        commit_claim(store, &mut writer, &claim, deps, recorded.clone(), sink)?;
        out.push(ProbeClaim {
            probe: probe.probe,
            id: claim.id(),
            witness_seq: witness.seq,
        });
    }
    writer.close(store)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use fdcare_core::ids::WorldInstance;
    use fdcare_core::registry::{Milestone, load_sources, parse_toml};

    use super::*;
    use crate::ledger::{CellMacKey, InMemoryFaultStore, NoopTraceSink};
    use crate::tape::{TapeRegistry, populate_section_10_4_week_1_tape};

    const SOURCES: &str = include_str!("../../../registries/sources.toml");

    fn seeded() -> (InMemoryFaultStore, WeekOneClaims) {
        let mut store = InMemoryFaultStore::new(b"claims-test");
        for (cell, byte) in [(CellId::Tape, 0x57), (CellId::Case, 0x58), (CellId::Claim, 0x59)] {
            store.set_cell_mac_key(WorldKind::Sim, cell, CellMacKey::from_bytes([byte; 32]));
        }
        let mut writer =
            LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut NoopTraceSink)
                .unwrap();
        let tape = populate_section_10_4_week_1_tape(
            &mut TapeRegistry::new(WorldKind::Sim),
            &mut store,
            &mut writer,
            DcInstant::from_secs(8_600_000).unwrap(),
            DcInstant::EPOCH,
            &mut NoopTraceSink,
        )
        .unwrap();
        writer.close(&mut store).unwrap();
        let sources = load_sources(&parse_toml(SOURCES).unwrap(), Milestone::M0).unwrap();
        let world = WorldRef::new(WorldKind::Sim, WorldInstance::mint("W-reads").unwrap());
        let seeded =
            seed_week_1_claims(&mut store, &world, &tape, &sources, &mut NoopTraceSink).unwrap();
        (store, seeded)
    }

    fn view(store: &mut InMemoryFaultStore) -> ClaimLedgerView {
        ClaimLedgerView::open(
            store,
            WorldKind::Sim,
            &[CellId::Case, CellId::Claim, CellId::Tape],
            &mut NoopTraceSink,
        )
        .unwrap()
    }

    #[test]
    fn seeds_leaves_a_derived_claim_an_absence_and_a_forgery_from_the_real_tape() {
        let (mut store, seeded) = seeded();
        let roles: Vec<SeededRole> = seeded.claims.iter().map(|c| c.role).collect();
        let leaves = roles.iter().filter(|r| **r == SeededRole::Leaf).count();
        assert_eq!(leaves, 6, "every admitted week-1 lane yields one leaf");
        assert_eq!(seeded.skipped.len(), 1);
        assert_eq!(seeded.skipped[0].lane, "tx-crematory-annual");
        assert_eq!(
            (seeded.skipped[0].source.as_deref(), seeded.skipped[0].code),
            (Some("3.03"), 265)
        );
        let view = view(&mut store);
        let derived = view.read(&store, seeded.first(SeededRole::Derived).unwrap().id).unwrap();
        assert_eq!(derived.provenance().parent_ids.len(), 6);
        assert_eq!(
            (derived.evidence(), derived.color(), derived.state()),
            (EvidenceClass::Derived, Color::Green, KnowledgeState::Known)
        );
        assert_eq!(
            derived.repr(),
            &point(8_600_000.0),
            "StatCan paused at the epoch is the oldest"
        );
        let absence = seeded.first(SeededRole::Absence).unwrap();
        assert_eq!(absence.lane.as_deref(), Some("statcan-13-10-0768"));
        let absence = view.read(&store, absence.id).unwrap();
        assert_eq!(
            (absence.evidence(), absence.color(), absence.state()),
            (EvidenceClass::Measured, Color::Amber, KnowledgeState::Estimated)
        );
        let forged = seeded.first(SeededRole::Forged).unwrap().id;
        let err = view.read(&store, forged).unwrap_err();
        assert_eq!((err.code(), err.field()), (238, Some("color")));
        for leaf in seeded.claims.iter().filter(|c| c.role == SeededRole::Leaf) {
            let claim = view.read(&store, leaf.id).unwrap();
            assert_eq!(claim.id(), leaf.id);
            assert_eq!(claim.evidence(), EvidenceClass::Measured);
        }
    }

    #[test]
    fn reads_refuse_unknown_ids_and_altered_cas_bytes() {
        let (mut store, seeded) = seeded();
        let unknown = ClaimId::from_digest(Digest32::blake3(b"not a claim"));
        assert_eq!(view(&mut store).read(&store, unknown).unwrap_err().code(), 346);
        // An altered stored claim body fails the anchored chain read itself (235), before decode.
        let leaf = seeded.first(SeededRole::Leaf).unwrap().id;
        assert!(store.flip_cas_byte(WorldKind::Sim, leaf.as_digest(), 40, 1));
        let err = ClaimLedgerView::open(
            &mut store,
            WorldKind::Sim,
            &[CellId::Case, CellId::Claim, CellId::Tape],
            &mut NoopTraceSink,
        )
        .unwrap_err();
        assert_eq!(err.code(), 235, "{err}");
    }

    #[test]
    fn seeds_cooler_probe_claims_read_back_from_their_site_register() {
        let mut store = InMemoryFaultStore::new(b"probe-test");
        for (cell, byte) in [(CellId::Site, 0x61), (CellId::Claim, 0x62)] {
            store.set_cell_mac_key(WorldKind::Sim, cell, CellMacKey::from_bytes([byte; 32]));
        }
        let world = WorldRef::new(WorldKind::Sim, WorldInstance::mint("W-units").unwrap());
        let tenant = TenantId::mint("operator-units").unwrap();
        let at = DcInstant::from_secs(8_600_000).unwrap();
        let probes =
            seed_cooler_probe_claims(&mut store, &world, &tenant, at, &mut NoopTraceSink).unwrap();
        assert_eq!(
            probes
                .iter()
                .map(|p| (p.probe, p.witness_seq))
                .collect::<Vec<_>>(),
            [("P-1", 0), ("P-2", 1)]
        );
        let cells = [CellId::Claim, CellId::Site];
        let view =
            ClaimLedgerView::open(&mut store, WorldKind::Sim, &cells, &mut NoopTraceSink).unwrap();
        let mut ids = view.ids().collect::<Vec<_>>();
        ids.sort_unstable();
        let mut want = probes.iter().map(|p| p.id).collect::<Vec<_>>();
        want.sort_unstable();
        assert_eq!(ids, want);
        for (probe, seeded) in COOLER_PROBES.iter().zip(&probes) {
            let claim = view.read(&store, seeded.id).unwrap();
            assert_eq!(claim.evidence(), EvidenceClass::Measured);
            assert_eq!(
                (claim.qty().quantity.as_str(), claim.qty().unit.as_str()),
                ("temperature", probe.unit)
            );
            assert_eq!(
                claim.repr(),
                &Representation::Interval {
                    lo: Bound::Finite(probe.bounds.0),
                    hi: Bound::Finite(probe.bounds.1),
                    kind: IntervalKind::Enclosure,
                }
            );
            let witness = Digest32::blake3(probe.witness);
            assert_eq!(claim.provenance().input_set_digest, Some(witness));
            assert_eq!(
                claim.confidentiality().tenants,
                BTreeSet::from([tenant.clone()])
            );
        }
        // Each claim depends on its CELL-SITE record, so an anchor without that register is not
        // closed (INV-LEDGER-6) and no view opens.
        let bare = ClaimLedgerView::open(
            &mut store,
            WorldKind::Sim,
            &[CellId::Claim],
            &mut NoopTraceSink,
        );
        assert!(bare.is_err());
    }
}
