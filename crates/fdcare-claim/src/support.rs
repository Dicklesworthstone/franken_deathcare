//! Spatial, entity, and temporal support types, additivity classification, and quantity specs
//! (plan §7.4, §8.4, §9.4; K layer rank 0, std-only, `#![forbid(unsafe_code)]`).
//!
//! Extended with full change-of-support lattice joins in M1 (`BD-074`).

use fdcare_core::ids::{
    BgId, CaseId, CatchmentDefId, CbsaId, CdUid, ClusterId, CmaId, CohortKey, ContractId, Country,
    DaId, DrawId, FamilyDigest, Fips, IssuerId, MarketDefId, MixRuleId, OperatorId, OriginId,
    PeriodId, ProvCode, RemainsUnitId, ResourceId, SectionId, SiteCalendarId, SiteId, SourceId,
    SpaceId, StateCode, TenantDecedentKey, TrustId,
};
use fdcare_core::time::{CivilDate, ContractLife, MmwrWeek};

/// Spatial or entity support unit of a [`Claim`] (all 26 variants from plan §9.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SupportUnit {
    Space(SpaceId),
    Section(SectionId),
    Site(SiteId),
    Resource(ResourceId),
    Cluster(ClusterId),
    Catchment(CatchmentDefId),
    Market(MarketDefId),
    Origin(OriginId),
    OriginSite { origin: OriginId, site: SiteId },
    BlockGroup(BgId),
    DisseminationArea(DaId),
    County(Fips),
    CensusDivision(CdUid),
    Cbsa(CbsaId),
    Cma(CmaId),
    State(StateCode),
    Province(ProvCode),
    Nation(Country),
    Case(CaseId),
    Decedent(TenantDecedentKey),
    Unit(RemainsUnitId),
    Contract(ContractId),
    Cohort(CohortKey),
    Trust(TrustId),
    Operator(OperatorId),
    NonSpatial,
    SealedWorld { family: FamilyDigest, draw: DrawId },
}

impl SupportUnit {
    /// Return `true` iff this unit lies on synthetic `SealedWorld` support (`INV-CLAIM-4`).
    #[must_use]
    pub const fn is_sealed_world(&self) -> bool {
        matches!(self, Self::SealedWorld { .. })
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Space(id) => {
                out.push(0);
                id.encode_canonical(out);
            }
            Self::Section(id) => {
                out.push(1);
                id.encode_canonical(out);
            }
            Self::Site(id) => {
                out.push(2);
                id.encode_canonical(out);
            }
            Self::Resource(id) => {
                out.push(3);
                id.encode_canonical(out);
            }
            Self::Cluster(id) => {
                out.push(4);
                id.encode_canonical(out);
            }
            Self::Catchment(id) => {
                out.push(5);
                id.encode_canonical(out);
            }
            Self::Market(id) => {
                out.push(6);
                id.encode_canonical(out);
            }
            Self::Origin(id) => {
                out.push(7);
                id.encode_canonical(out);
            }
            Self::OriginSite { origin, site } => {
                out.push(8);
                origin.encode_canonical(out);
                site.encode_canonical(out);
            }
            Self::BlockGroup(id) => {
                out.push(9);
                id.encode_canonical(out);
            }
            Self::DisseminationArea(id) => {
                out.push(10);
                id.encode_canonical(out);
            }
            Self::County(id) => {
                out.push(11);
                id.encode_canonical(out);
            }
            Self::CensusDivision(id) => {
                out.push(12);
                id.encode_canonical(out);
            }
            Self::Cbsa(id) => {
                out.push(13);
                id.encode_canonical(out);
            }
            Self::Cma(id) => {
                out.push(14);
                id.encode_canonical(out);
            }
            Self::State(id) => {
                out.push(15);
                id.encode_canonical(out);
            }
            Self::Province(id) => {
                out.push(16);
                id.encode_canonical(out);
            }
            Self::Nation(c) => {
                out.push(17);
                c.encode_canonical(out);
            }
            Self::Case(id) => {
                out.push(18);
                id.encode_canonical(out);
            }
            Self::Decedent(id) => {
                out.push(19);
                id.encode_canonical(out);
            }
            Self::Unit(id) => {
                out.push(20);
                id.encode_canonical(out);
            }
            Self::Contract(id) => {
                out.push(21);
                id.encode_canonical(out);
            }
            Self::Cohort(id) => {
                out.push(22);
                id.encode_canonical(out);
            }
            Self::Trust(id) => {
                out.push(23);
                id.encode_canonical(out);
            }
            Self::Operator(id) => {
                out.push(24);
                id.encode_canonical(out);
            }
            Self::NonSpatial => out.push(25),
            Self::SealedWorld { family, draw } => {
                out.push(26);
                family.encode_canonical(out);
                draw.encode_canonical(out);
            }
        }
    }
}

/// Temporal grain of a claim support (all 10 variants from plan §9.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TemporalSupport {
    Instant,
    Day {
        cal: SiteCalendarId,
        date: CivilDate,
    },
    MmwrWeek(MmwrWeek),
    SourceWeek {
        source: SourceId,
        label: String,
    },
    Month {
        year: i16,
        month: u8,
    },
    Quarter {
        year: i16,
        quarter: u8,
    },
    Year(i16),
    FiscalPeriod {
        issuer: IssuerId,
        period: PeriodId,
    },
    ContractLife(ContractLife),
    Perpetual,
}

impl TemporalSupport {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Instant => out.push(0),
            Self::Day { cal, date } => {
                out.push(1);
                cal.encode_canonical(out);
                out.extend_from_slice(&date.to_unix_days().to_le_bytes());
            }
            Self::MmwrWeek(w) => {
                out.push(2);
                out.extend_from_slice(&w.year().to_le_bytes());
                out.push(w.week());
            }
            Self::SourceWeek { source, label } => {
                out.push(3);
                source.encode_canonical(out);
                encode_str(label, out);
            }
            Self::Month { year, month } => {
                out.push(4);
                out.extend_from_slice(&year.to_le_bytes());
                out.push(*month);
            }
            Self::Quarter { year, quarter } => {
                out.push(5);
                out.extend_from_slice(&year.to_le_bytes());
                out.push(*quarter);
            }
            Self::Year(y) => {
                out.push(6);
                out.extend_from_slice(&y.to_le_bytes());
            }
            Self::FiscalPeriod { issuer, period } => {
                out.push(7);
                issuer.encode_canonical(out);
                period.encode_canonical(out);
            }
            Self::ContractLife(cl) => {
                out.push(8);
                cl.contract.encode_canonical(out);
                out.extend_from_slice(&cl.from.as_micros().to_le_bytes());
                match cl.to.terminal_instant() {
                    None => out.push(0),
                    Some(t) => {
                        out.push(1);
                        out.extend_from_slice(&t.as_micros().to_le_bytes());
                    }
                }
            }
            Self::Perpetual => out.push(9),
        }
    }
}

/// Composite support: spatial/entity unit × temporal grain × optional cluster (§9.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Support {
    pub unit: SupportUnit,
    pub time: TemporalSupport,
    pub cluster: Option<ClusterId>,
}

impl Support {
    #[must_use]
    pub const fn new(unit: SupportUnit, time: TemporalSupport, cluster: Option<ClusterId>) -> Self {
        Self {
            unit,
            time,
            cluster,
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.unit.encode_canonical(out);
        self.time.encode_canonical(out);
        match &self.cluster {
            None => out.push(0),
            Some(c) => {
                out.push(1);
                c.encode_canonical(out);
            }
        }
    }
}

/// Extensive additivity kind (§9.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ExtBy {
    Count,
    Money,
    Duration,
}

impl ExtBy {
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Count => 0,
            Self::Money => 1,
            Self::Duration => 2,
        }
    }
}

/// Intensive weighting kind (§9.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum WeightKind {
    Deaths,
    Cases,
    Population,
    Money,
    Time,
}

impl WeightKind {
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Deaths => 0,
            Self::Cases => 1,
            Self::Population => 2,
            Self::Money => 3,
            Self::Time => 4,
        }
    }
}

/// Additivity classification carried on every [`Claim`] (§9.4, included in `FMT-CLAIM-1` id).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Additivity {
    Extensive { by: ExtBy },
    Intensive { weight: WeightKind },
    NonAdditive { rule: Option<MixRuleId> },
    Quantile,
    ExpectedCount,
}

impl Additivity {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Extensive { by } => {
                out.push(0);
                out.push(by.tag());
            }
            Self::Intensive { weight } => {
                out.push(1);
                out.push(weight.tag());
            }
            Self::NonAdditive { rule } => {
                out.push(2);
                match rule {
                    None => out.push(0),
                    Some(r) => {
                        out.push(1);
                        r.encode_canonical(out);
                    }
                }
            }
            Self::Quantile => out.push(3),
            Self::ExpectedCount => out.push(4),
        }
    }
}

/// Quantity specification carrying unit, basis, and data/population vintage (NL-17, §7.4, §8.4).
///
/// Every component enters `FMT-CLAIM-1` canonical hashing so changing quantity, unit, basis,
/// or vintage produces a distinct `ClaimId`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct QtySpec {
    pub quantity: String,
    pub unit: String,
    pub basis: String,
    pub vintage: String,
    pub pop_vintage: Option<String>,
}

impl QtySpec {
    #[must_use]
    pub fn new(
        quantity: impl Into<String>,
        unit: impl Into<String>,
        basis: impl Into<String>,
        vintage: impl Into<String>,
    ) -> Self {
        Self {
            quantity: quantity.into(),
            unit: unit.into(),
            basis: basis.into(),
            vintage: vintage.into(),
            pop_vintage: None,
        }
    }

    #[must_use]
    pub fn with_pop_vintage(mut self, pop_vintage: impl Into<String>) -> Self {
        self.pop_vintage = Some(pop_vintage.into());
        self
    }

    /// Return `true` iff `self` and `other` share identical basis and vintage (NL-17).
    #[must_use]
    pub fn same_basis_and_vintage(&self, other: &Self) -> bool {
        self.basis == other.basis
            && self.vintage == other.vintage
            && self.pop_vintage == other.pop_vintage
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        encode_str(&self.quantity, out);
        encode_str(&self.unit, out);
        encode_str(&self.basis, out);
        encode_str(&self.vintage, out);
        match &self.pop_vintage {
            None => out.push(0),
            Some(pv) => {
                out.push(1);
                encode_str(pv, out);
            }
        }
    }
}

pub(crate) fn encode_str(s: &str, out: &mut Vec<u8>) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
