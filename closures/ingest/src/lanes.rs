//! Licence-lane enforcement at ingest (`fdcare-ingest::lanes`, BD-036; plan §32.4, §32.6, §32.7).
//!
//! [`LaneGate`] runs the S0 `fdcare_core::rights::firewall` guards on a pull before any byte is
//! persisted, then hands an admitted pull to [`SnapshotStore::admit_snapshot`]:
//!
//! 1. `257` — a T3/excluded source (the excluded list, the catalog, or an `Excluded` label): no
//!    bytes stored;
//! 2. `258` — personal data in the raw bytes or manifest text (`G-PII-INGEST`, stripped before
//!    persistence): nothing written;
//! 3. `265` — the manifest's stored `lane` disagrees with `storage_lane(label, shape)`;
//! 4. `260` — terms not `Confirmed`, or a `terms_sha256` that differs from the last admitted pull
//!    (`G-TERMS-DRIFT`): a hold record is written under `quarantine/`, nothing else.
//!
//! [`LaneGate::check_ingest_flow`] applies the flow guards to an ingest into a given sink (an
//! agent-conduit or raw-fixture ingest bypasses the airlock and refuses).

use std::collections::BTreeSet;
use std::fs;

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{DataEncoding, DataPath, SinkKind};
use fdcare_core::rights::Shape;
use fdcare_core::rights::firewall::{
    DistributionPolicy, FirewallRefusal, FirewallVerdict, Flow, FlowCheck, LaneLabel, Sensitivity,
    StoragePlacement, detect_personal_data, evaluate_flow, guard_260_terms_drift,
    guard_265_lane_disagreement, storage_lane,
};

use crate::snapshot::{SnapshotAdmissionGuard, SnapshotRefusal, SnapshotStore, SourceCatalog, SourceManifest};

/// One pull presented for lane admission: the manifest, its raw bytes, and the label inputs the
/// manifest does not carry (sensitivity and shape).
#[derive(Clone, Copy, Debug)]
pub struct LaneAdmission<'a> {
    pub manifest: &'a SourceManifest,
    pub raw_bytes: Option<&'a [u8]>,
    pub sensitivity: Sensitivity,
    pub shape: Shape,
}

impl LaneAdmission<'_> {
    /// The full firewall label of this pull.
    #[must_use]
    pub fn label(&self) -> LaneLabel {
        LaneLabel::new(self.manifest.rights.clone(), self.sensitivity)
    }
}

/// An admitted pull.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LaneAdmitted {
    pub manifest_digest: Digest32,
    pub placement: StoragePlacement,
}

/// Lane firewall in front of a [`SnapshotStore`].
#[derive(Clone, Debug)]
pub struct LaneGate<'a> {
    store: &'a SnapshotStore,
    catalog: Option<&'a SourceCatalog>,
    excluded: BTreeSet<String>,
    policy: DistributionPolicy,
    require_pop_vintage: bool,
}

impl<'a> LaneGate<'a> {
    /// Gate over `store`, checking admission against `catalog` when given. Distribution is closed
    /// (ODR-07) until [`Self::with_distribution_policy`] says otherwise.
    #[must_use]
    pub fn new(store: &'a SnapshotStore, catalog: Option<&'a SourceCatalog>) -> Self {
        Self {
            store,
            catalog,
            excluded: BTreeSet::new(),
            policy: DistributionPolicy::closed(),
            require_pop_vintage: false,
        }
    }

    /// Source ids on the T3 blocklist (`registries/excluded_sources.toml`).
    #[must_use]
    pub fn with_excluded_sources<I, S>(mut self, ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.excluded.extend(ids.into_iter().map(Into::into));
        self
    }

    #[must_use]
    pub fn with_distribution_policy(mut self, policy: DistributionPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// Forwarded to [`SnapshotStore::admit_snapshot`] (mortality-rate pulls need `pop_vintage`).
    #[must_use]
    pub const fn require_pop_vintage(mut self, required: bool) -> Self {
        self.require_pop_vintage = required;
        self
    }

    /// Run the lane guards, then persist through [`SnapshotStore::admit_snapshot`].
    pub fn admit(&self, req: &LaneAdmission<'_>) -> Result<LaneAdmitted, SnapshotRefusal> {
        let admission = self.store.lock_admission()?;
        self.admit_with_guard(req, &admission)
    }

    /// Apply every lane guard and persist under an already-held store admission
    /// guard. Its store identity is checked before inspecting or publishing data.
    pub fn admit_with_guard(
        &self,
        req: &LaneAdmission<'_>,
        admission: &SnapshotAdmissionGuard<'_>,
    ) -> Result<LaneAdmitted, SnapshotRefusal> {
        admission.require_store(self.store)?;
        let m = req.manifest;
        let label = req.label();

        // 1. 257: T3 sources hold no bytes (INV-DATA-6).
        if self.excluded.contains(&m.source_id) {
            return Err(self.refused(
                m,
                SnapshotRefusal::excluded_t3(
                    Some(m.source_id.clone()),
                    "source is on the T3 blocklist (excluded_sources.toml); no bytes stored",
                ),
            ));
        }
        if let Some(catalog) = self.catalog {
            catalog
                .require_admitted(&m.source_id)
                .map_err(|r| self.refused(m, r))?;
        }
        if let Err(r) = storage_lane(&label, req.shape) {
            return Err(self.refused(m, firewall_to_snapshot(&r, &m.source_id)));
        }

        // 2. 258: G-PII-INGEST strips personal data before persistence (INV-DATA-7).
        if let Some((field, pattern)) = personal_data_in(m, req.raw_bytes) {
            return Err(self.refused(
                m,
                SnapshotRefusal::pii_at_ingest(
                    Some(m.source_id.clone()),
                    format!(
                        "personal data pattern '{pattern}' in {field}; G-PII-INGEST strips before persistence"
                    ),
                ),
            ));
        }

        // 3. 265: the stored lane must equal storage_lane(label, shape).
        let placement = guard_265_lane_disagreement(m.lane, &label, req.shape)
            .map_err(|r| self.refused(m, firewall_to_snapshot(&r, &m.source_id)))?;

        // 4. 260: confirmed terms, unchanged since the last admitted pull (G-TERMS-DRIFT).
        if !label.terms_confirmed() {
            return Err(self.refused(
                m,
                SnapshotRefusal::terms_drift_quarantined(
                    Some(m.source_id.clone()),
                    "source terms are not Confirmed; quarantined until terms are read",
                ),
            ));
        }
        let prior = self.store.latest_for_source(&m.source_id)?;
        if let Some(r) =
            guard_260_terms_drift(prior.as_ref().map(|p| &p.terms_sha256), &m.terms_sha256)
        {
            let hold = self.store.terms_drift_hold_path(m);
            fs::write(&hold, format!("{}\n", m.to_canonical_json())).map_err(|e| {
                SnapshotRefusal::manifest_corrupt(
                    Some(m.source_id.clone()),
                    format!("write G-TERMS-DRIFT hold record {}: {e}", hold.display()),
                )
            })?;
            tracing::warn!(
                source_id = %m.source_id,
                new_terms_sha256 = %m.terms_sha256.to_hex(),
                hold_record = %hold.display(),
                refusal_code = "FDCARE-REF-260",
                guard = r.guard,
                "lanes: held pull under G-TERMS-DRIFT"
            );
            return Err(firewall_to_snapshot(&r, &m.source_id));
        }

        // 5. Persist (immutability, CAS digests, edition and pop_vintage rules live there).
        let manifest_digest =
            admission.admit_snapshot(m, req.raw_bytes, self.catalog, self.require_pop_vintage)?;
        tracing::info!(
            source_id = %m.source_id,
            lane = %placement.as_str(),
            shape = %req.shape.as_str(),
            sensitivity = %req.sensitivity,
            manifest_digest = %manifest_digest.to_hex(),
            "lanes: admitted pull into its derived lane"
        );
        Ok(LaneAdmitted {
            manifest_digest,
            placement,
        })
    }

    /// Apply the flow guards to an ingest of `label` into `sink` (path `ingest`).
    pub fn check_ingest_flow(
        &self,
        source_id: &str,
        label: &LaneLabel,
        shape: Shape,
        sink: SinkKind,
        encoding: DataEncoding,
    ) -> Result<(), SnapshotRefusal> {
        if !label.rights.respects_source_terms(source_id) {
            return Err(SnapshotRefusal::terms_drift_quarantined(
                Some(source_id.to_owned()), "OPEN-DATA-3 internal-only label missing or weakened",
            ));
        }
        let flow = Flow::new(sink, encoding, DataPath::Ingest);
        match evaluate_flow(&FlowCheck::new(label, shape, flow, &self.policy)) {
            FirewallVerdict::Allow => Ok(()),
            FirewallVerdict::Refuse(r) => {
                tracing::warn!(
                    source_id = %source_id,
                    sink = sink.as_str(),
                    encoding = encoding.as_str(),
                    refusal_code = r.code_u16(),
                    guard = r.guard,
                    "lanes: refused ingest flow"
                );
                Err(firewall_to_snapshot(&r, source_id))
            }
        }
    }

    fn refused(&self, m: &SourceManifest, r: SnapshotRefusal) -> SnapshotRefusal {
        tracing::warn!(
            source_id = %m.source_id,
            refusal_code = r.code,
            exit_code = r.exit_code,
            store = %self.store.root().display(),
            "lanes: refused pull before persistence"
        );
        r
    }
}

/// Map a firewall refusal onto the ingest refusal shape, with name, exit and fix text taken from
/// the embedded refusal registry (§32.7).
#[must_use]
pub fn firewall_to_snapshot(r: &FirewallRefusal, source_id: &str) -> SnapshotRefusal {
    let detail = format!("{}: {}", r.guard, r.detail);
    match r.registry_entry() {
        Some(entry) => SnapshotRefusal {
            code: entry.id.as_str(),
            code_num: r.code_u16(),
            name: entry.name.as_str(),
            exit_code: i32::from(entry.exit.as_u8()),
            fix: entry.fix_hint.as_str(),
            source_id: Some(source_id.to_owned()),
            detail,
        },
        // Fail closed: a code missing from the embedded catalog still refuses (exit 7).
        None => SnapshotRefusal::rights_label_weakened(
            Some(source_id.to_owned()),
            format!(
                "firewall code {} is missing from the embedded refusal catalog; {detail}",
                r.code_u16()
            ),
        ),
    }
}

/// First personal-data hit in the raw bytes or the manifest's free-text fields: `(field, pattern)`.
fn personal_data_in(
    m: &SourceManifest,
    raw_bytes: Option<&[u8]>,
) -> Option<(&'static str, &'static str)> {
    if let Some(bytes) = raw_bytes
        && let Some(p) = detect_personal_data(&String::from_utf8_lossy(bytes))
    {
        return Some(("raw_payload", p));
    }
    let mut fields: Vec<(&'static str, &str)> = vec![
        ("source_id", m.source_id.as_str()),
        ("tape_lane", m.tape_lane.as_str()),
        ("domain", m.domain.as_str()),
        ("data_vintage", m.data_vintage.as_str()),
    ];
    if let Some(pv) = &m.pop_vintage {
        fields.push(("pop_vintage", pv.as_str()));
    }
    if let Some(ed) = &m.edition {
        fields.push(("edition.source", ed.source.as_str()));
        fields.push(("edition.edition", ed.edition.as_str()));
    }
    fields
        .into_iter()
        .find_map(|(field, text)| detect_personal_data(text).map(|p| (field, p)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use fdcare_core::rights::{AccessState, FreshnessState, LicenceLane, SourceRights};
    use fdcare_core::time::{CivilDate, DcInstant};

    use crate::snapshot::{CaptureStatus, sha256_bytes};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let seq = SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "fdcare_ingest_lanes_{label}_{}_{seq}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("create temp dir");
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Every file under `root` (relative paths), to prove "nothing written".
    fn files_under(root: &Path) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).expect("read dir") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    out.insert(
                        path.strip_prefix(root)
                            .expect("under root")
                            .display()
                            .to_string(),
                    );
                }
            }
        }
        out
    }

    fn manifest(payload: &[u8], fetched_us: i64, vintage: &str, terms: &str) -> SourceManifest {
        SourceManifest {
            wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
            resolver: None,
            source_id: "2.04".to_owned(),
            tape_lane: "cpi-segd02".to_owned(),
            domain: "prices-labour".to_owned(),
            lane: LicenceLane::CoreT0T1,
            pull_date_utc: CivilDate::new(2026, 11, 30).expect("date"),
            fetched: DcInstant::from_micros(fetched_us),
            data_vintage: vintage.to_owned(),
            pop_vintage: None,
            cas_blake3: Digest32::blake3(payload),
            content_sha256: sha256_bytes(payload),
            terms_sha256: sha256_bytes(terms.as_bytes()),
            rights: SourceRights::public_core(
                Digest32::blake3(b"lin-2.04"),
                Digest32::blake3(terms.as_bytes()),
            ),
            edition: None,
            access: AccessState::BulkDownload,
            acquisition: None,
            pii_stripped_attestation: Some(Digest32::blake3(b"pii-ok-2.04")),
            freshness: FreshnessState::Current,
            capture_status: CaptureStatus::Fixture {
                fixture_id: "unit-lanes".to_owned(),
                byte_len: payload.len() as u64,
            },
        }
    }

    fn assert_registry_refusal(r: &SnapshotRefusal, code: u16) {
        assert_eq!(r.code_num, code, "{r:?}");
        assert_eq!(r.exit_code, 7, "{r:?}");
        let entry = fdcare_core::refusal::RefusalCatalog::embedded_m0()
            .get_active(code)
            .expect("active code");
        assert_eq!(r.fix, entry.fix_hint, "fix text is the registry's (§32.7)");
        assert_eq!(r.name, entry.name);
    }

    #[test]
    fn pii_strip_before_persistence_refuses_258_and_writes_nothing() {
        let tmp = TempDir::new("pii");
        let store = SnapshotStore::open(&tmp.0).expect("open");
        let gate = LaneGate::new(&store, None);
        let before = files_under(&tmp.0);
        for payload in [
            b"decedent_name,county\nJane Q Roe,48201\n".as_slice(),
            b"county,residence\n48201,1234 Elm St\n".as_slice(),
            b"county,dob\n48201,1950-03-02\n".as_slice(),
        ] {
            let m = manifest(payload, 1_796_040_000_000_000, "2026-10", "BLS v1");
            let err = gate
                .admit(&LaneAdmission {
                    manifest: &m,
                    raw_bytes: Some(payload),
                    sensitivity: Sensitivity::Public,
                    shape: Shape::CountTable,
                })
                .expect_err("personal data refuse");
            assert_registry_refusal(&err, 258);
        }
        assert_eq!(files_under(&tmp.0), before, "nothing written");
        assert!(store.load_history().expect("history").is_empty());
    }

    #[test]
    fn t3_source_refuses_257_with_no_bytes_stored() {
        let tmp = TempDir::new("t3");
        let store = SnapshotStore::open(&tmp.0).expect("open");
        let before = files_under(&tmp.0);
        let payload = b"site,count\nsyn-1,42\n";

        let mut m = manifest(payload, 1_796_040_000_000_000, "2026-10", "BLS v1");
        m.rights = SourceRights::excluded_t3(Digest32::blake3(b"lin-t3"), "policy-forbidden");
        let gate = LaneGate::new(&store, None);
        let err = gate
            .admit(&LaneAdmission {
                manifest: &m,
                raw_bytes: Some(payload),
                sensitivity: Sensitivity::Public,
                shape: Shape::RecordLevel,
            })
            .expect_err("excluded label");
        assert_registry_refusal(&err, 257);

        let listed = manifest(payload, 1_796_040_000_000_000, "2026-10", "BLS v1");
        let gate = LaneGate::new(&store, None).with_excluded_sources(["2.04"]);
        let err = gate
            .admit(&LaneAdmission {
                manifest: &listed,
                raw_bytes: Some(payload),
                sensitivity: Sensitivity::Public,
                shape: Shape::RecordLevel,
            })
            .expect_err("blocklisted id");
        assert_registry_refusal(&err, 257);

        assert_eq!(files_under(&tmp.0), before, "no bytes stored");
        assert!(!store.cas_blob_path(Digest32::blake3(payload)).exists());
    }

    #[test]
    fn stored_lane_disagreement_refuses_265() {
        let tmp = TempDir::new("lane");
        let store = SnapshotStore::open(&tmp.0).expect("open");
        let before = files_under(&tmp.0);
        let gate = LaneGate::new(&store, None);
        let payload = b"series,value\nCUUR0000SEGD02,332.4\n";

        // Internal sensitivity derives L-INT; the manifest claims L-CORE.
        let m = manifest(payload, 1_796_040_000_000_000, "2026-10", "BLS v1");
        let err = gate
            .admit(&LaneAdmission {
                manifest: &m,
                raw_bytes: Some(payload),
                sensitivity: Sensitivity::Internal,
                shape: Shape::RecordLevel,
            })
            .expect_err("internal stored as core");
        assert_registry_refusal(&err, 265);

        // A share-alike label derives L-ODBL; the manifest claims L-CORE.
        let mut odbl = manifest(payload, 1_796_040_000_000_000, "2026-10", "BLS v1");
        odbl.rights = SourceRights::odbl_t1_sa(
            Digest32::blake3(b"lin"),
            Digest32::blake3(b"BLS v1"),
            Digest32::blake3(b"attr"),
        );
        let err = gate
            .admit(&LaneAdmission {
                manifest: &odbl,
                raw_bytes: Some(payload),
                sensitivity: Sensitivity::Public,
                shape: Shape::Geometry,
            })
            .expect_err("odbl stored as core");
        assert_registry_refusal(&err, 265);
        assert_eq!(files_under(&tmp.0), before);
    }

    #[test]
    fn terms_drift_holds_260_with_a_hold_record_and_keeps_the_earlier_vintage() {
        let tmp = TempDir::new("drift");
        let store = SnapshotStore::open(&tmp.0).expect("open");
        let gate = LaneGate::new(&store, None);
        let p1 = b"series,value\nCUUR0000SEGD02,332.4\n";
        let m1 = manifest(p1, 1_796_040_000_000_000, "2026-10", "BLS v1");
        let admitted = gate
            .admit(&LaneAdmission {
                manifest: &m1,
                raw_bytes: Some(p1),
                sensitivity: Sensitivity::Public,
                shape: Shape::RecordLevel,
            })
            .expect("first pull admitted");
        assert_eq!(
            admitted.placement,
            StoragePlacement::Lane(LicenceLane::CoreT0T1)
        );
        let first_manifest = store.manifest_file_path(&m1.source_id, admitted.manifest_digest);
        let first_bytes = fs::read(&first_manifest).expect("first manifest");

        let p2 = b"series,value\nCUUR0000SEGD02,333.1\n";
        let m2 = manifest(p2, 1_798_632_000_000_000, "2026-11", "BLS v2 changed terms");
        let err = gate
            .admit(&LaneAdmission {
                manifest: &m2,
                raw_bytes: Some(p2),
                sensitivity: Sensitivity::Public,
                shape: Shape::RecordLevel,
            })
            .expect_err("terms drift");
        assert_registry_refusal(&err, 260);
        let hold = store.terms_drift_hold_path(&m2);
        let held = fs::read_to_string(&hold).expect("hold record written");
        assert_eq!(held, format!("{}\n", m2.to_canonical_json()));
        assert_eq!(store.load_history().expect("history").len(), 1);
        assert_eq!(fs::read(&first_manifest).expect("intact"), first_bytes);
        assert!(!store.cas_blob_path(Digest32::blake3(p2)).exists());
    }

    #[test]
    fn thc_internal_capture_round_trips_but_relabelled_or_exported_bytes_fail_closed() {
        let tmp = TempDir::new("thc");
        let store = SnapshotStore::open(&tmp.0).expect("open");
        let catalog = SourceCatalog::parse_str(include_str!("../../../registries/sources.toml")).unwrap();
        let gate = LaneGate::new(&store, Some(&catalog));
        let payload = b"site,count\nsyn-1,42\n";
        let mut m = manifest(payload, 1_796_040_000_000_000, "2026-10", "synthetic internal terms");
        m.source_id = "4.14".into();
        m.tape_lane = "thc-atlas".into();
        m.domain = "cemeteries".into();
        let admit = |manifest: &SourceManifest| gate.admit(&LaneAdmission {
            manifest, raw_bytes: Some(payload), sensitivity: Sensitivity::Public, shape: Shape::RecordLevel,
        });
        let before = files_under(&tmp.0);
        assert_registry_refusal(&admit(&m).unwrap_err(), 260);
        assert_eq!(files_under(&tmp.0), before);
        let unrestricted = m.rights.clone();
        m.rights = m.rights.for_source(&m.source_id);
        let admitted = admit(&m).unwrap();
        assert_eq!(admitted.placement, StoragePlacement::Lane(LicenceLane::CoreT0T1));
        let persisted = fs::read_to_string(store.manifest_file_path(&m.source_id, admitted.manifest_digest)).unwrap();
        let restored = SourceManifest::from_json_line(persisted.trim_end()).unwrap();
        assert_eq!(restored, m);
        let files = files_under(&tmp.0);
        let label = LaneLabel::new(restored.rights.clone(), Sensitivity::Public);
        for encoding in [DataEncoding::Raw, DataEncoding::Derived] {
            for (sink, code) in [(SinkKind::Fixture, 260), (SinkKind::PublicRelease, 259),
                                 (SinkKind::UpstreamPatch, 259), (SinkKind::AgentContext, 260)] {
                let rejected = gate.check_ingest_flow(&m.source_id, &label, Shape::RecordLevel, sink, encoding);
                assert_registry_refusal(&rejected.unwrap_err(), code);
            }
        }
        for restore_exports in [true, false] {
            let mut forged = restored.clone();
            if restore_exports {
                forged.rights.export.clone_from(&unrestricted.export);
            } else {
                forged.rights.obligations.clear();
            }
            assert_ne!(forged.canonical_digest(), admitted.manifest_digest);
            assert_registry_refusal(&SourceManifest::from_json_line(&forged.to_canonical_json()).unwrap_err(), 260);
            assert_registry_refusal(&admit(&forged).unwrap_err(), 260);
        }
        assert_eq!(files_under(&tmp.0), files);
    }

    #[test]
    fn unconfirmed_terms_refuse_260_before_persistence() {
        let tmp = TempDir::new("unconfirmed");
        let store = SnapshotStore::open(&tmp.0).expect("open");
        let before = files_under(&tmp.0);
        let payload = b"site,count\nsyn-1,42\n";
        let mut m = manifest(payload, 1_796_040_000_000_000, "2026-10", "THC");
        m.rights.terms = fdcare_core::rights::TermsStatus::Unconfirmed;
        let err = LaneGate::new(&store, None)
            .admit(&LaneAdmission {
                manifest: &m,
                raw_bytes: Some(payload),
                sensitivity: Sensitivity::Public,
                shape: Shape::RecordLevel,
            })
            .expect_err("unconfirmed");
        assert_registry_refusal(&err, 260);
        assert_eq!(files_under(&tmp.0), before);
    }

    #[test]
    fn ingest_flow_guards_refuse_airlock_bypass_and_raw_odbl() {
        let tmp = TempDir::new("flow");
        let store = SnapshotStore::open(&tmp.0).expect("open");
        let gate = LaneGate::new(&store, None);
        let core = LaneLabel::new(
            SourceRights::public_core(Digest32::blake3(b"lin"), Digest32::blake3(b"terms")),
            Sensitivity::Public,
        );
        let err = gate
            .check_ingest_flow(
                "4.02",
                &core,
                Shape::RecordLevel,
                SinkKind::McpPayload,
                DataEncoding::Raw,
            )
            .expect_err("agent conduit ingest");
        assert_registry_refusal(&err, 260);
        let err = gate
            .check_ingest_flow(
                "4.02",
                &core,
                Shape::RecordLevel,
                SinkKind::Fixture,
                DataEncoding::Raw,
            )
            .expect_err("raw fixture ingest");
        assert_registry_refusal(&err, 260);
        gate.check_ingest_flow(
            "4.02",
            &core,
            Shape::RecordLevel,
            SinkKind::Fixture,
            DataEncoding::Derived,
        )
        .expect("derived fixture ingest allowed");

        let odbl = LaneLabel::new(
            SourceRights::odbl_t1_sa(
                Digest32::blake3(b"lin"),
                Digest32::blake3(b"terms"),
                Digest32::blake3(b"attr"),
            ),
            Sensitivity::Public,
        );
        let err = gate
            .check_ingest_flow(
                "4.03",
                &odbl,
                Shape::Geometry,
                SinkKind::Log,
                DataEncoding::Raw,
            )
            .expect_err("raw odbl in a log");
        assert_registry_refusal(&err, 254);
    }
}
