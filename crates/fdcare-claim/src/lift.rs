//! L-05 lifted claim-algebra modules from `franken_mining @ 0647adfd258ee9e36b2fdb3eae538a5edd8bbd53`
//! (plan §7.3 ADR-CLAIM-01, §30.7, `FD-MINE-00`, `GATE-LIFT-01`, `INV-SCOPE-3`).
//!
//! Lifted files under `lift/` are never edited in place (527 `LiftDrift`).
//! Cross-crate paths (`fmine_core`, `fmine_evidence`, `fmine_time`) resolve through
//! the private [`bridge`] adapter backed by S0 `fdcare-core`.

pub(crate) mod bridge;

pub mod cone;
pub mod epistemic;
pub mod evidence_origin;
#[allow(dead_code)]
pub mod label;
pub mod refclass;
pub mod repr;

/// Evaluate the 6 deterministic L-05 golden components covering all 7 lifted files against
/// `origin_archive/goldens/l05_claim_algebra.toml` (`GATE-LIFT-01`, `FD-MINE-00`).
///
/// Returns `(global_digest_hex, Vec<(component_name, component_blake3_hex)>)`.
#[must_use]
pub fn evaluate_l05_golden_components() -> (String, Vec<(&'static str, String)>) {
    use bridge::fmine_core::codec::Encoder;
    use bridge::fmine_core::hash::{blake3_hash, sha256};
    use bridge::fmine_core::id::{ObjectId, PrefixKind};
    use bridge::fmine_evidence::{Refusal, RefusalCode};
    use bridge::fmine_time::{Anchor, RecordTime, TimeEvidence};
    use cone::replay::{ReplayStore, ReplayView, verify_replay};
    use cone::{Availability, ConeCut, NodeKind, TemporalGraph, TemporalNode};
    use epistemic::{
        AoaStatus, AssertionSource, EpistemicStatus, EvidenceClass, HypothesisSetId,
        KnowledgeState, KuKind,
    };
    use evidence_origin::{
        BatchBiasModel, BatchGroupId, OriginId, OriginReading, OriginRelation, RelationStatus,
        evaluate_origin_batch_model,
    };
    use label::{Confidentiality, LabelRegistry};
    use refclass::{EpsilonContamination, RefClassRegistry};
    use repr::{ClaimRepresentation, DistSpec, IntervalKind};

    fn b3_hex(data: &[u8]) -> String {
        blake3_hash(data).to_hex()
    }

    // 1. epistemic.rs
    let epistemic_hex = {
        let mut buf = Vec::new();
        let classes = [
            EvidenceClass::Measured,
            EvidenceClass::Derived,
            EvidenceClass::ModelledCalibrated,
            EvidenceClass::ModelledUncalibrated,
            EvidenceClass::Elicited,
            EvidenceClass::Transferred {
                aoa: AoaStatus::Inside,
            },
            EvidenceClass::Transferred {
                aoa: AoaStatus::NotAssessed,
            },
            EvidenceClass::Transferred {
                aoa: AoaStatus::Outside,
            },
            EvidenceClass::Assumed,
            EvidenceClass::Assertion {
                source: AssertionSource::Agent,
            },
            EvidenceClass::Assertion {
                source: AssertionSource::Extraction,
            },
            EvidenceClass::Assertion {
                source: AssertionSource::Issuer,
            },
            EvidenceClass::Assertion {
                source: AssertionSource::Secondary,
            },
        ];
        for &a in &classes {
            for &b in &classes {
                buf.extend_from_slice(&a.meet(b).tag());
                buf.push(u8::from(a <= b));
            }
        }
        let states = [
            KnowledgeState::NotApplicable,
            KnowledgeState::Known,
            KnowledgeState::Estimated,
            KnowledgeState::Stale,
            KnowledgeState::Unknown,
            KnowledgeState::Indeterminate,
            KnowledgeState::Conflicted,
            KnowledgeState::NotObservable,
            KnowledgeState::Redacted,
        ];
        for &a in &states {
            for &b in &states {
                buf.push(a.and(b).tag());
            }
        }
        let h1 = HypothesisSetId(ObjectId::from_canonical_bytes(PrefixKind::Model, b"hyp-a"));
        let h2 = HypothesisSetId(ObjectId::from_canonical_bytes(PrefixKind::Model, b"hyp-b"));
        let eps = [
            EpistemicStatus::KnownKnown,
            EpistemicStatus::KnownUnknown(KuKind::Aleatory),
            EpistemicStatus::KnownUnknown(KuKind::Parametric),
            EpistemicStatus::KnownUnknown(KuKind::Structural { set: h1 }),
            EpistemicStatus::KnownUnknown(KuKind::Structural { set: h2 }),
            EpistemicStatus::UnmodelledBudget,
        ];
        for &a in &eps {
            for &b in &eps {
                buf.extend_from_slice(&a.and(b).tag());
            }
        }
        b3_hex(&buf)
    };

    // 2. label.rs
    let label_hex = {
        let mut buf = Vec::new();
        let reg = LabelRegistry::new(["jv-1", "jv-2"], ["W-A", "W-B", "W-C"]).expect("registry");
        let wa = reg.wall("W-A").expect("W-A");
        let wb = reg.wall("W-B").expect("W-B");
        let wc = reg.wall("W-C").expect("W-C");
        let v1 = reg.venture("jv-1").expect("jv-1");
        let v2 = reg.venture("jv-2").expect("jv-2");

        let labels = [
            Confidentiality::public(),
            Confidentiality::internal(),
            Confidentiality::venture(v1.clone()),
            Confidentiality::venture(v2.clone()),
            Confidentiality::venture(v1.clone()).join(&Confidentiality::venture(v2)),
            Confidentiality::mnpi(wa.clone()),
            Confidentiality::mnpi(wb.clone()),
            Confidentiality::mnpi(wa).join(&Confidentiality::mnpi(wb)),
            Confidentiality::mnpi(wc).join(&Confidentiality::venture(v1)),
        ];
        for a in &labels {
            for b in &labels {
                let j = a.join(b);
                buf.push(u8::from(a.leq(b)));
                buf.push(u8::from(a.leq(&j)));
                buf.push(u8::from(b.leq(&j)));
                let mut enc = Encoder::new_frame(*b"LBLV", 1);
                enc.put_str(&j.to_string());
                let bytes = enc.finish();
                buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                buf.extend_from_slice(&bytes);
            }
        }
        b3_hex(&buf)
    };

    // 3. refclass.rs
    let refclass_hex = {
        let toml = r#"
schema_version = 1
[[refclass]]
id = "REFCLASS-CAPEX-GREENFIELD"
domain = "capex"
population = "canonical-gb32"
n = 42
period = "2000-2025"
inclusion_rule = "audited-overrun-series"
similarity_justification = "same cost-overrun distribution"
status = "verified"
epsilon_bps = 2500
ref_mean_multiplier_bps = 12800
ref_std_multiplier_bps = 3500
source_document = "gb32-oracle"
source_e_ids = "E001"

[[refclass]]
id = "REFCLASS-DEMAND-SEASONAL"
domain = "demand"
population = "regional-series"
n = 120
period = "2010-2025"
inclusion_rule = "complete-weekly-panel"
similarity_justification = "regional mortality seasonality"
status = "verified"
epsilon_bps = 1500
ref_mean_multiplier_bps = 11200
ref_std_multiplier_bps = 2500
source_document = "seasonal-oracle"
source_e_ids = "E002"
"#;
        let reg = RefClassRegistry::parse(toml).expect("parse registry");
        let rc1 =
            EpsilonContamination::from_registry(&reg, "REFCLASS-CAPEX-GREENFIELD", None).unwrap();
        let rc2 =
            EpsilonContamination::from_registry(&reg, "REFCLASS-DEMAND-SEASONAL", None).unwrap();
        let zero = EpsilonContamination::try_new(None, 0).unwrap();

        let mut buf = Vec::new();
        for rc in [&rc1, &rc2, &zero] {
            for &(base_m, base_s) in &[
                (1000.0_f64, 100.0_f64),
                (250.0, 25.0),
                (42.5, 3.75),
                (10_000.0, 1_250.0),
            ] {
                let (mu, sd) = rc.blend_moments(base_m, base_s).unwrap();
                buf.extend_from_slice(&mu.to_le_bytes());
                buf.extend_from_slice(&sd.to_le_bytes());
            }
        }
        for code in [
            EpsilonContamination::try_new(None, 2500).unwrap_err().code,
            EpsilonContamination::try_new(None, 10_001)
                .unwrap_err()
                .code,
            EpsilonContamination::from_registry(&reg, "REFCLASS-UNKNOWN-999", None)
                .unwrap_err()
                .code,
            rc1.blend_moments(0.0, 100.0).unwrap_err().code,
        ] {
            buf.extend_from_slice(code.as_bytes());
            buf.push(0);
        }
        b3_hex(&buf)
    };

    // 4. repr.rs
    let repr_hex = {
        let mut buf = Vec::new();
        let dists = [
            DistSpec::Normal {
                mean: 1.85,
                std_dev: 0.25,
            },
            DistSpec::LogNormal {
                mu: 0.4,
                sigma: 0.35,
            },
            DistSpec::Beta {
                alpha: 2.5,
                beta: 5.0,
            },
            DistSpec::Gamma {
                shape: 3.0,
                scale: 12.5,
            },
            DistSpec::StudentT {
                df: 5.0,
                loc: 100.0,
                scale: 8.0,
            },
            DistSpec::Uniform { lo: 10.0, hi: 25.0 },
            DistSpec::Triangular {
                lo: 1.0,
                mode: 2.0,
                hi: 4.5,
            },
            DistSpec::Dirichlet {
                alphas: vec![1.0, 2.0, 3.5],
            },
        ];
        for d in &dists {
            let bytes = d.to_bytes().unwrap();
            buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            buf.extend_from_slice(&bytes);
        }
        for d in [&dists[0], &dists[1], &dists[5], &dists[6]] {
            for p in [0.1, 0.25, 0.5, 0.75, 0.9] {
                let q = d.quantile(p).unwrap().unwrap();
                let p_back = d.cdf(q).unwrap().unwrap();
                buf.extend_from_slice(&q.to_le_bytes());
                buf.extend_from_slice(&p_back.to_le_bytes());
            }
        }
        let scen_id = ObjectId::from_canonical_bytes(PrefixKind::Scenario, b"scen-2026");
        let cal_id = ObjectId::from_canonical_bytes(PrefixKind::Calibration, b"cal-2026");
        let clm_id = ObjectId::from_canonical_bytes(PrefixKind::Claim, b"clm-parent");
        let variants = [
            ClaimRepresentation::Point,
            ClaimRepresentation::Distribution(dists[0].clone()),
            ClaimRepresentation::Ensemble {
                index_space: scen_id,
                artifact_sha256: sha256(b"realizations-blob"),
            },
            ClaimRepresentation::Quantiles(vec![(1000, 1.2), (5000, 1.8), (9000, 2.6)]),
            ClaimRepresentation::Interval {
                lo: 1400.0,
                hi: 1520.0,
                kind: IntervalKind::Conformal {
                    level_bps: 8000,
                    calibration_id: cal_id,
                },
            },
            ClaimRepresentation::Interval {
                lo: 0.0,
                hi: 100.0,
                kind: IntervalKind::Manski,
            },
            ClaimRepresentation::Category {
                scheme: "FDCARE-TEST".to_string(),
                code: "Verified".to_string(),
            },
            ClaimRepresentation::Projected {
                value: 1460.0,
                policy_id: "disclosure.p50.v1".to_string(),
                of: clm_id,
            },
            ClaimRepresentation::Refused {
                code: RefusalCode::parse("FMINE-REF-201").unwrap(),
                detail: "oracle-refusal".to_string(),
            },
        ];
        for v in &variants {
            let bytes = v.to_bytes().unwrap();
            buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            buf.extend_from_slice(&bytes);
        }
        b3_hex(&buf)
    };

    // 5. evidence_origin.rs
    let origin_hex = {
        let model = BatchBiasModel {
            sigma_b: 0.05,
            sigma_eps: 0.20,
            nominal_level: 0.95,
        };
        let reviewed = || RelationStatus::Reviewed {
            reviewer_role: "qaqc-reviewer".to_string(),
        };
        let batch_reading = |id: &str, origin: &str, val: f64, batch: &str| OriginReading {
            reading_id: id.to_string(),
            origin_id: OriginId::parse(origin).unwrap(),
            value: val,
            rounding_interval: None,
            relation: OriginRelation::SharedSystematicError {
                group_id: BatchGroupId::parse(batch).unwrap(),
            },
            status: reviewed(),
            vintage_rank: 1,
        };
        let copy_reading = |id: &str, copy_origin: &str, of_origin: &str, val: f64| OriginReading {
            reading_id: id.to_string(),
            origin_id: OriginId::parse(copy_origin).unwrap(),
            value: val,
            rounding_interval: None,
            relation: OriginRelation::PublicationCopy {
                of_origin: OriginId::parse(of_origin).unwrap(),
            },
            status: reviewed(),
            vintage_rank: 1,
        };

        let b1_4: Vec<OriginReading> = (0..4)
            .map(|i| batch_reading(&format!("r{i}"), &format!("assay-b1-{i}"), 2.50, "batch-1"))
            .collect();
        let b1_16: Vec<OriginReading> = (0..16)
            .map(|i| batch_reading(&format!("r{i}"), &format!("assay-b1-{i}"), 2.50, "batch-1"))
            .collect();
        let mut with_reprints = b1_4.clone();
        for i in 0..4 {
            with_reprints.push(copy_reading(
                &format!("copy-{i}"),
                &format!("reprint-b1-{i}"),
                &format!("assay-b1-{i}"),
                2.50,
            ));
        }
        let mut two_batches = b1_4.clone();
        for i in 0..4 {
            two_batches.push(batch_reading(
                &format!("r2-{i}"),
                &format!("assay-b2-{i}"),
                2.60,
                "batch-2",
            ));
        }

        let mut buf = Vec::new();
        for case in [&b1_4, &b1_16, &with_reprints, &two_batches] {
            let res = evaluate_origin_batch_model(case, model).unwrap();
            buf.push(res.knowledge_state.tag());
            buf.extend_from_slice(&res.estimate.unwrap().to_le_bytes());
            buf.extend_from_slice(&res.measurement_var.unwrap().to_le_bytes());
            buf.extend_from_slice(&res.measurement_sd.unwrap().to_le_bytes());
            let (lo, hi) = res.measurement_interval.unwrap();
            buf.extend_from_slice(&lo.to_le_bytes());
            buf.extend_from_slice(&hi.to_le_bytes());
            buf.extend_from_slice(&(res.collapsed_copies as u64).to_le_bytes());
            buf.extend_from_slice(res.result_digest.as_bytes());
        }
        b3_hex(&buf)
    };

    // 6. cone.rs + cone/replay.rs
    let cone_hex = {
        let mk_id = |bytes: &[u8]| ObjectId::from_canonical_bytes(PrefixKind::Claim, bytes);
        let source = |bytes: &[u8], available_at: i64, seq: u64| TemporalNode {
            id: mk_id(bytes),
            kind: NodeKind::Observation,
            parents: vec![],
            availability: Availability::Source {
                available_at: Some(available_at),
            },
            recorded_at: Some(RecordTime::new(
                "site",
                seq,
                available_at,
                TimeEvidence::HostSynced,
            )),
        };
        let (a, b, root) = (mk_id(b"2"), mk_id(b"3"), mk_id(b"sum of two inputs"));
        let mut store = ReplayStore::new();
        for bytes in [b"2".as_slice(), b"3", b"sum of two inputs"] {
            store.insert(mk_id(bytes), bytes.to_vec()).unwrap();
        }
        let mut root_node = source(b"sum of two inputs", 3, 3);
        root_node.kind = NodeKind::Claim;
        root_node.parents = vec![a, b];
        root_node.availability = Availability::Derived {
            performed_at: Some(3),
            declared_available_at: Some(3),
        };
        let nodes = vec![source(b"2", 1, 1), source(b"3", 2, 2), root_node];
        let graph = TemporalGraph::new(nodes).unwrap();
        let cut = ConeCut {
            decision_ns: 10,
            anchor: Anchor::new([("site", 10)]).unwrap(),
        };
        let cone = graph.check(root, &cut).unwrap();
        let cert = verify_replay(
            &store,
            &graph,
            root,
            &cut,
            |view: &mut ReplayView<'_>| -> Result<Vec<u8>, Refusal> {
                let av = view.read(a)?[0] - b'0';
                let bv = view.read(b)?[0] - b'0';
                Ok(vec![b'0' + av + bv])
            },
        )
        .unwrap();

        let mut buf = Vec::new();
        buf.extend_from_slice(&(cone.nodes().len() as u64).to_le_bytes());
        buf.extend_from_slice(cert.cone_digest().as_bytes());
        buf.extend_from_slice(cert.output_digest().as_bytes());
        buf.extend_from_slice(cert.digest().as_bytes());
        b3_hex(&buf)
    };

    let components = vec![
        ("epistemic_meet_64_and_state_81", epistemic_hex),
        ("label_join_semilattice_closure", label_hex),
        ("refclass_gb32_blending_and_validation", refclass_hex),
        ("repr_canonical_wire_codec_and_quantiles", repr_hex),
        ("evidence_origin_reprint_and_gls_variance", origin_hex),
        ("cone_temporal_dag_and_replay_certificate", cone_hex),
    ];

    let mut global_in = Vec::new();
    global_in.extend_from_slice(b"fdcare:golden:l05:v1\0");
    for (name, hex) in &components {
        global_in.extend_from_slice(name.as_bytes());
        global_in.push(b'=');
        global_in.extend_from_slice(hex.as_bytes());
        global_in.push(b'\n');
    }
    let global_digest = b3_hex(&global_in);

    (global_digest, components)
}
