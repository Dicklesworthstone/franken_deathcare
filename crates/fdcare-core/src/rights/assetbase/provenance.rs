//! What an artifact was made from: the `FMT-LINEAGE-1` node its contract names, each input with its
//! licence standing, and the rights its sources leave it.
//!
//! Nothing here is read from an artifact's own statements. [`super::make_manifest`] computes it from
//! the rows and the pinned catalog, on writing and again on opening, so a reader can hold a recorded
//! node to it ([`ArtifactProvenance::check_recorded`]).

use super::*;
use crate::rights::firewall::{FirewallRefusal, LaneLabel, Sensitivity, StoragePlacement};
use crate::rights::lineage::{
    G_LINEAGE, InputLicence, LineageArtifact, LineageInput, REF_ODBL_LINEAGE_MISSING,
    classify_lineage, guard_266_lineage,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactProvenance {
    lane: LicenceLane,
    rights: SourceRights,
    /// In the order of the node: ascending by digest, then role.
    inputs: Vec<LineageInput>,
    lineage: LineageNode,
}

impl ArtifactProvenance {
    /// `sources` are the ones the rows use. The core an ODbL layer joins gives it keys alone, and
    /// `make_manifest`'s callers have already refused a core with an ODbL source.
    pub(super) fn new<'a>(
        format: &str,
        content: Digest32,
        core: Option<Digest32>,
        sources: impl IntoIterator<Item = &'a CatalogSource>,
    ) -> Result<Self, AssetbaseError> {
        let mut rights: Option<SourceRights> = None;
        let mut standing: BTreeMap<Digest32, InputLicence> = BTreeMap::new();
        for source in sources {
            rights = Some(match rights {
                Some(previous) => previous.join(&source.rights),
                None => source.rights.clone(),
            });
            let licence = InputLicence::of(&public(&source.rights), source.lineage.odbl);
            // One snapshot under two source names keeps the stricter standing.
            let kept = standing.entry(source.manifest).or_insert(licence);
            *kept = (*kept).max(licence);
        }
        let rights = rights.ok_or_else(invalid)?;
        let own = if core.is_some() {
            InputLicence::Odbl
        } else {
            InputLicence::NonOdbl
        };
        let mut inputs: Vec<_> = standing
            .into_iter()
            .map(|(digest, licence)| LineageInput::new(digest, InputRole::ValueSource, licence))
            .collect();
        inputs.push(LineageInput::new(content, InputRole::Rendering, own));
        inputs.extend(core.map(|core| {
            LineageInput::key_only_join(core, InputLicence::NonOdbl, InputLicence::NonOdbl)
        }));
        inputs.sort();
        let lineage = LineageNode {
            inputs: inputs.iter().map(|i| (i.digest, i.role)).collect(),
            transform: Digest32::blake3(format.as_bytes()),
            odbl: classify_lineage(&inputs),
        };
        Ok(Self {
            lane: if core.is_some() {
                LicenceLane::OdblT1Sa
            } else {
                LicenceLane::CoreT0T1
            },
            rights,
            inputs,
            lineage,
        })
    }

    /// The store the artifact belongs in.
    #[must_use]
    pub const fn lane(&self) -> LicenceLane {
        self.lane
    }

    /// The join of its sources' rights.
    #[must_use]
    pub const fn rights(&self) -> &SourceRights {
        &self.rights
    }

    /// The node the artifact's contract names. Its canonical bytes are what a writer records.
    #[must_use]
    pub const fn lineage(&self) -> &LineageNode {
        &self.lineage
    }

    #[must_use]
    pub fn inputs(&self) -> &[LineageInput] {
        &self.inputs
    }

    /// The label its rows carry. Both layers are public source records.
    #[must_use]
    pub fn label(&self) -> LaneLabel {
        public(&self.rights)
    }

    /// Hold the node recorded beside the artifact to what it was made from: `266` when none is
    /// recorded, or when the recorded one names other inputs, roles, another class or transform.
    pub fn check_recorded(
        &self,
        recorded: Option<&LineageNode>,
    ) -> Result<OdblClass, FirewallRefusal> {
        let class = guard_266_lineage(&LineageArtifact {
            node: recorded,
            inputs: &self.inputs,
            label: &self.label(),
            placement: StoragePlacement::Lane(self.lane),
        })?;
        if recorded == Some(&self.lineage) {
            Ok(class)
        } else {
            Err(FirewallRefusal::new(
                REF_ODBL_LINEAGE_MISSING,
                G_LINEAGE,
                "FMT-LINEAGE-1 node records another transform than the artifact's",
            ))
        }
    }
}

fn public(rights: &SourceRights) -> LaneLabel {
    LaneLabel::new(rights.clone(), Sensitivity::Public)
}
