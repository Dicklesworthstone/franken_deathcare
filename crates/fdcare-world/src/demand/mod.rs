//! Deterministic mortality-vintage replay and revision-aware demand baselines.
//!
//! The importer consumes the existing S0 aggregate capture profile of
//! FMT-VINTAGE-1, not native publisher files. It authenticates the manifest,
//! observations and terms before admitting a single cell. Native TSV/WDS
//! interpretation remains in the ingest closure; main never links that closure.
//!
//! Counts and reporting triangles here are internal, rights-bearing modelling
//! inputs. They are not a public release view, rate estimate, live-data witness
//! or forecast registration. In particular, an opaque aggregate selector is
//! never silently interpreted as an age, sex or calendar field.

pub mod chain_ladder;
mod importer;
pub mod reliability;

pub use importer::{
    DemandArchive, DemandCellKey, DemandCount, DemandError, DemandSeries, DemandSeriesRequest,
    DemandSnapshot, DemandSource, DemandTimeline, ExpectedVintage, ImportedChainLadder,
    MissingReason, RevisionCause, RevisionChange, RevisionStep, TimelineEntry,
};
pub use reliability::{
    CellReliability, EditionReliabilityRules, MortalityMeasure, PROGRAM_MIN_DEATHS,
    ReliabilityError, ReliabilityState, ReliabilityTag, assess_reliability, assess_wonder_cell,
};
