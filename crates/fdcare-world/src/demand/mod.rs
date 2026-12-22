//! Deterministic mortality-vintage replay and revision-aware demand baselines.
//!
//! The importers consume the existing S0 aggregate capture profile and native
//! WONDER captures of FMT-VINTAGE-1. Each authenticates its original manifest,
//! observations and interpretation inputs before admitting a single cell. The
//! native parser is shared through S0; main never links the ingest closure.
//!
//! Counts and reporting triangles here are internal, rights-bearing modelling
//! inputs. They are not a public release view, rate estimate, live-data witness
//! or forecast registration. In particular, an opaque aggregate selector is
//! never silently interpreted as an age, sex or calendar field.

pub mod chain_ladder;
mod edition;
mod importer;
mod native;
pub mod release;
pub mod reliability;
pub mod revision;
mod statcan;

pub use edition::{EditionCells, WonderEdition, WonderEditions, garwood_limits, reliable_from};
pub use importer::{
    DemandArchive, DemandCellKey, DemandCount, DemandError, DemandSeries, DemandSeriesRequest,
    DemandSnapshot, DemandSource, DemandTimeline, ExpectedVintage, ImportedChainLadder,
    ImportedRevisionBaseline, MissingReason, RevisionCause, RevisionChange, RevisionStep,
    TimelineEntry,
};

pub use native::{
    NativeCellKey, NativeDemandSeries, NativeDemandTimeline, NativeExpectedVintage,
    NativeImportedChainLadder, NativeImportedRevisionBaseline, NativeRevisionStep,
    NativeSeriesRequest, NativeTimelineEntry, NativeWonderArchive, NativeWonderInput,
    NativeWonderSnapshot,
};
pub use reliability::{
    CellReliability, EditionReliabilityRules, MortalityMeasure, PROGRAM_MIN_DEATHS,
    ReliabilityError, ReliabilityState, ReliabilityTag, assess_reliability, assess_wonder_cell,
};
pub use statcan::{
    NativeStatCanArchive, NativeStatCanImportedChainLadder, NativeStatCanImportedRevisionBaseline,
    NativeStatCanInput, NativeStatCanRevisionReport, NativeStatCanSeries,
    NativeStatCanSeriesRequest, NativeStatCanSnapshot, NativeStatCanTimeline,
    NativeStatCanTimelineEntry, StatCanExpectedVintage,
};
