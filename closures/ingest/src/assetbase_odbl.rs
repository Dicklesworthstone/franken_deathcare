//! Physically separate ODbL atlas producer. The shared JSONL codec retains OSM
//! provenance here; the only join to the exact pinned core is an opaque SiteId.

use std::path::Path;

use fdcare_core::ids::SiteId;
use fdcare_core::rights::CrossingContract;
use fdcare_core::rights::assetbase::{AssetbaseCatalog, AssetbaseCore, AssetbaseOdbl, OdblGeom};

use crate::assetbase_core::{ArtifactReceipt, AtlasWriterContext, AtlasWriterError, publish};

#[derive(Clone, Debug)]
pub struct OdblArtifact {
    assetbase: AssetbaseOdbl,
    catalog: AssetbaseCatalog,
}

impl OdblArtifact {
    pub fn build(
        core: &AssetbaseCore,
        records: Vec<(SiteId, OdblGeom)>,
        context: &AtlasWriterContext<'_>,
    ) -> Result<Self, AtlasWriterError> {
        let catalog = context.verified_catalog()?;
        let assetbase = AssetbaseOdbl::build(core, records, &catalog, context.producer)?;
        Ok(Self { assetbase, catalog })
    }

    pub fn assetbase(&self) -> &AssetbaseOdbl {
        &self.assetbase
    }

    pub fn catalog(&self) -> &AssetbaseCatalog {
        &self.catalog
    }

    pub fn contract(&self) -> &CrossingContract {
        self.assetbase.contract()
    }

    pub fn write(&self, root: &Path) -> Result<ArtifactReceipt, AtlasWriterError> {
        publish(
            root,
            "odbl",
            "jsonl",
            self.assetbase.content(),
            &self.assetbase.manifest_bytes(),
            self.assetbase.digest(),
            self.assetbase.provenance().lineage(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assetbase_core::{
        CoreArtifact,
        tests::{captured_source, scratch, site},
    };
    use fdcare_core::ids::{Digest32, SourceId, VintageRef};
    use fdcare_core::rights::assetbase::OsmFeatureKind;
    use std::collections::BTreeMap;
    use std::fs;

    #[test]
    fn odbl_and_core_stay_physically_separate_and_preserve_exact_join_pin() {
        let root = scratch("two-lanes");
        let (store, catalog, manifest) = captured_source(&root, false);
        let source = SourceId::mint(&manifest.source_id).unwrap();
        let access = BTreeMap::from([(source.clone(), manifest.access.clone())]);
        let manifests = [manifest];
        let producer = Digest32::blake3(b"synthetic-build");
        let context = AtlasWriterContext {
            snapshots: &store,
            catalog: &catalog,
            catalog_access: &access,
            manifests: &manifests,
            producer,
        };
        let core = CoreArtifact::build(vec![site(source.as_str())], &context).unwrap();
        let core_receipt = core.write(&root.join("atlas")).unwrap();
        let core_bytes_before = fs::read(&core_receipt.content_path).unwrap();
        let (store, catalog, manifest) = captured_source(&root.join("odbl-input"), true);
        let source = SourceId::mint(&manifest.source_id).unwrap();
        let access = BTreeMap::from([(source.clone(), manifest.access.clone())]);
        let manifests = [manifest];
        let context = AtlasWriterContext {
            snapshots: &store,
            catalog: &catalog,
            catalog_access: &access,
            manifests: &manifests,
            producer,
        };
        let row = (
            core.assetbase().sites()[0].id,
            OdblGeom {
                source,
                source_vintage: VintageRef::mint("synthetic-2026").unwrap(),
                feature: OsmFeatureKind::Way,
                osm_id: 123,
                latitude_e7: 300_000_000,
                longitude_e7: -970_000_000,
            },
        );
        let odbl = OdblArtifact::build(core.assetbase(), vec![row.clone()], &context).unwrap();
        let odbl_receipt = odbl.write(&root.join("atlas")).unwrap();
        assert!(
            odbl_receipt
                .content_path
                .starts_with(root.join("atlas/odbl/jsonl"))
        );
        assert_eq!(
            fs::read(&core_receipt.content_path).unwrap(),
            core_bytes_before
        );
        assert_eq!(odbl.assetbase().core_digest(), core.assetbase().digest());
        let reopened = AssetbaseOdbl::open(
            &fs::read(odbl_receipt.manifest_path).unwrap(),
            odbl_receipt.artifact_digest,
            &fs::read(odbl_receipt.content_path).unwrap(),
            odbl.catalog(),
            core.assetbase(),
        )
        .unwrap();
        assert_eq!(reopened, *odbl.assetbase());
        assert!(
            !String::from_utf8(core_bytes_before)
                .unwrap()
                .contains("osm_id")
        );
        let unknown_site = (SiteId::mint(999), row.1);
        assert_eq!(
            OdblArtifact::build(core.assetbase(), vec![unknown_site], &context)
                .unwrap_err()
                .code(),
            254
        );
    }
}
