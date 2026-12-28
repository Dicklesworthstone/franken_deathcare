//! `fdcare-cli::envelope` — canonical `FMT-ENV-1` (v `"1.0"` + N−1 `"0.9"`) envelope surface,
//! real computed `EpistemicSummary`, `BatchStream` (`ADR-GUARD-06`), `ProtectedContinuation`
//! (`R3-M22`), M0 active-verb golden builders, and `GATE-ENV-DC-01` / `fuzz:fmt-env-1` helpers
//! (plan §11.4–§11.5, §28.6–§28.7, §28.13; `BD-054`).
//!
//! Re-exports the pure §11.4 `FMT-ENV-1` core from `fdcare-claim::envelope` so `fdcare-cli` and
//! `xtask check-envelopes` share one exact codec and validator with zero drift and zero `asupersync`
//! leakage into `xtask`.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

pub use fdcare_claim::envelope::{
    AdvisoryItem, AnchorFreshness, AnchorHead, BATCH_EXIT_PRECEDENCE, BatchExecutor,
    BatchInputItem, BatchStream, DEFAULT_PAGE_LIMIT, DeadlineItem, DeadlineState, EffectState,
    Envelope, EnvelopeAnchor, EnvelopeBuilder, EnvelopeCertificate, EnvelopeClaim,
    EnvelopeClaimProvenance, EnvelopeClaimRepr, EnvelopeError, EnvelopeReceipt, EnvelopeRefusal,
    EnvelopeRequirementOutcome, EnvelopeStatus, EnvelopeTraceEvent, EnvelopeVersion,
    EnvelopeWarning, EnvelopeWorld, EpistemicSummary, EvidenceRequirementCounts,
    FMT_ENV_0_9_TOP_LEVEL_KEYS, FMT_ENV_0_9_VERSION, FMT_ENV_1_TOP_LEVEL_KEYS, FMT_ENV_1_VERSION,
    FmtEnv1FuzzReport, HoldItem, HoldKind, InvocationOutput, JsonObject, JsonValue, ListPage,
    MAX_ENVELOPE_BYTES, MAX_JSON_DEPTH, MAX_JSON_NODES, MAX_PAGE_LIMIT,
    MAX_PROTECTED_ITEMS_PER_LIST, MandateRef, NextAction, PageInfo, ProtectedContinuation,
    ProtectedPager, ProvenanceSummary, RequirementSummaryCounts, SimRequirementCounts,
    StatusCounts, StreamItem, StreamSummary, VerifyOptions, absence_tag, calibration_tag,
    color_str, combine_stream_exit, evidence_class_str, exit_severity_rank, family_kind_str,
    format_dc_instant_rfc3339, knowledge_state_str, parse_dc_instant_rfc3339, parse_json_bounded,
    run_fmt_env_1_decoder_fuzz, s12_flag_keys, uu_tag,
};

use fdcare_claim::claim::{CalibrationFlag, Color};
use fdcare_claim::lift::epistemic::{EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::{FamilyKind, IndetReason};
use fdcare_claim::uu::UuTerm;
use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::refusal::{
    CommandTemplate, Locator, RaiseContext, RefusalBasis, RefusalCatalog, RefusalCode,
};
use fdcare_core::registry::{Milestone, VerbSeedRow, load_verbs, parse_toml};
use fdcare_core::time::DcInstant;

/// Canonical golden file stem for a verb name (`"world list"` -> `"world_list"`,
/// `"robot-docs"` -> `"robot_docs"`).
#[must_use]
pub fn verb_golden_slug(verb: &str) -> String {
    verb.trim().replace([' ', '-'], "_")
}

/// Canonical golden filename under `crates/fdcare-cli/tests/goldens/envelopes/`.
#[must_use]
pub fn verb_golden_filename(verb: &str) -> String {
    format!("{}.golden.json", verb_golden_slug(verb))
}

/// Load all compiled active M0 verb rows from `registries/verbs.toml` text.
pub fn load_active_m0_verbs_from_toml(raw: &str) -> Result<Vec<VerbSeedRow>, EnvelopeError> {
    let doc = parse_toml(raw).map_err(|e| {
        EnvelopeError::contract_violation("registries/verbs.toml", format!("TOML parse error: {e}"))
    })?;
    load_verbs(&doc, Milestone::M0).map_err(|e| {
        EnvelopeError::contract_violation("registries/verbs.toml", format!("verb load error: {e}"))
    })
}

/// Build the canonical set of valid verb names (plus registered aliases) from `registries/verbs.toml`.
pub fn load_known_verb_names_from_toml(raw: &str) -> Result<BTreeSet<String>, EnvelopeError> {
    let doc = parse_toml(raw).map_err(|e| {
        EnvelopeError::contract_violation("registries/verbs.toml", format!("TOML parse error: {e}"))
    })?;
    let mut names = BTreeSet::new();
    if let Some(arr) = doc.get("verb").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(tbl) = item.as_table() {
                if let Some(name) = tbl.get("name").and_then(|v| v.as_str()) {
                    names.insert(name.to_owned());
                }
                if let Some(aliases) = tbl.get("aliases").and_then(|v| v.as_array()) {
                    for a in aliases {
                        if let Some(alias) = a.as_str() {
                            names.insert(alias.to_owned());
                        }
                    }
                }
            }
        }
    }
    Ok(names)
}

fn golden_sim_world() -> EnvelopeWorld {
    EnvelopeWorld::new(
        WorldKind::Sim,
        "W-SIM-M0-GOLDEN",
        Some("T-SIM-01".to_owned()),
    )
    .expect("sim world")
}

fn golden_anchor(cell: &str, seq: u64, tag: &[u8]) -> EnvelopeAnchor {
    EnvelopeAnchor {
        heads: vec![AnchorHead {
            cell: cell.to_owned(),
            seq,
            digest: Digest32::blake3(tag).to_hex(),
        }],
        as_of: Some("2026-11-30T00:00:00Z".to_owned()),
        freshness: AnchorFreshness::Current,
    }
}

/// Build deterministic, sealed `FMT-ENV-1` golden envelopes for selected M0 seed rows in
/// `registries/verbs.toml` (BD-054). Every `epistemic` summary is computed from real claims,
/// coverage outcomes, evidence refs, and world/status inputs (never stamped as a constant).
pub fn build_m0_seed_verb_envelopes(
    catalog: &RefusalCatalog,
) -> Result<BTreeMap<String, Envelope>, EnvelopeError> {
    let mut out = BTreeMap::new();

    // 1. doctor: real cooler-temp claim + Indeterminate statutory temperature requirement + hold + deadline.
    {
        let temp_claim = EnvelopeClaim::new_interval(
            "C-DOC-COOLER-01",
            "temperature:degF",
            "case:C-101/Instant",
            "2026-11-30T00:00:00Z",
            EvidenceClass::Measured,
            Color::Green,
            KnowledgeState::Known,
            FamilyKind::World,
            CalibrationFlag::Uncalibrated,
            Some(&UuTerm::CatchAll {
                h0_bps: 200,
                floor_bps: 100,
            }),
            None,
            Some(37.5),
            Some(39.0),
            "Enclosure",
            EnvelopeClaimProvenance::synthetic(
                vec!["EVID-PROBE-01".to_owned()],
                None,
                vec!["L-CORE".to_owned()],
            ),
        )?;
        let req_claim = EnvelopeClaim::new_requirement(
            "C-DOC-REQ-TX-01",
            "requirement",
            "case:C-101/Instant",
            "2026-11-30T00:00:00Z",
            EvidenceClass::Measured,
            Color::Black,
            KnowledgeState::Indeterminate,
            CalibrationFlag::Uncalibrated,
            EnvelopeRequirementOutcome::SimIndeterminate {
                reason: IndetReason::BoundStraddled,
            },
            EnvelopeClaimProvenance::synthetic(
                vec!["EVID-PROBE-01".to_owned(), "EVID-TX-40F".to_owned()],
                Some("TX-2026.1".to_owned()),
                vec!["L-CORE".to_owned()],
            ),
        );
        let mut doctor_ext = JsonObject::new();
        doctor_ext.insert("component", JsonValue::Str("anchor".to_owned()));
        doctor_ext.insert("status", JsonValue::Str("healthy".to_owned()));
        doctor_ext.insert("agent_has_write_credential", JsonValue::Bool(false));

        let env = EnvelopeBuilder::new("doctor", EnvelopeStatus::Ok, 0)
            .world(golden_sim_world())
            .anchor(golden_anchor("CELL-CLAIM", 118, b"golden-doctor-118"))
            .data_extension("doctor", JsonValue::Object(doctor_ext))
            .add_claim(temp_claim)
            .add_claim(req_claim)
            .holds(vec![HoldItem {
                kind: HoldKind::Objection,
                id: "IL-DOC-001".to_owned(),
                predicate: "objection".to_owned(),
                clears_on: "ObjectionResolved".to_owned(),
            }])
            .deadlines(vec![DeadlineItem {
                subject: "C-101".to_owned(),
                kind: "EmbalmOrRefrigerateBy".to_owned(),
                due: DcInstant::from_secs(1_796_086_400).expect("due"),
                rule: "TX-HSC-651.404".to_owned(),
                state: DeadlineState::Known,
            }])
            .add_next_action(NextAction {
                command: CommandTemplate {
                    program: "fdcare".to_owned(),
                    verb: "why".to_owned(),
                    argv: vec!["493".to_owned()],
                },
                why: "inspect why straddled temperature bound stays Indeterminate".to_owned(),
                requires: "none".to_owned(),
            })
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("doctor".to_owned(), env);
    }

    // 2. capabilities: M0 surface capabilities with list pagination.
    {
        let mut cap_ext = JsonObject::new();
        cap_ext.insert("milestone", JsonValue::Str("M0".to_owned()));
        cap_ext.insert("envelope_format", JsonValue::Str("FMT-ENV-1".to_owned()));
        cap_ext.insert("real_lane", JsonValue::Str("closed".to_owned()));

        let env = EnvelopeBuilder::new("capabilities", EnvelopeStatus::Ok, 0)
            .world(golden_sim_world())
            .anchor(golden_anchor("CELL-CLAIM", 120, b"golden-capabilities-120"))
            .data_extension("capabilities", JsonValue::Object(cap_ext))
            .list_page(ListPage::new(DEFAULT_PAGE_LIMIT, None, None, false)?)
            .add_next_action(NextAction {
                command: CommandTemplate {
                    program: "fdcare".to_owned(),
                    verb: "robot-docs".to_owned(),
                    argv: vec!["refusals".to_owned()],
                },
                why: "inspect authoritative refusal catalogue".to_owned(),
                requires: "none".to_owned(),
            })
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("capabilities".to_owned(), env);
    }

    // 3. robot-docs: generated documentation topic index.
    {
        let mut rd_ext = JsonObject::new();
        rd_ext.insert("topic", JsonValue::Str("refusals".to_owned()));
        rd_ext.insert(
            "schema",
            JsonValue::Str("fdcare.robot_docs.refusals/1".to_owned()),
        );
        rd_ext.insert(
            "refusals_digest",
            JsonValue::Str(catalog.refusals_digest().to_owned()),
        );

        let env = EnvelopeBuilder::new("robot-docs", EnvelopeStatus::Ok, 0)
            .world(golden_sim_world())
            .anchor(golden_anchor("CELL-CLAIM", 121, b"golden-robot-docs-121"))
            .data_extension("robot_docs", JsonValue::Object(rd_ext))
            .add_next_action(NextAction {
                command: CommandTemplate {
                    program: "fdcare".to_owned(),
                    verb: "why".to_owned(),
                    argv: vec!["340".to_owned()],
                },
                why: "inspect ReservedActByAgent refusal details".to_owned(),
                requires: "none".to_owned(),
            })
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("robot-docs".to_owned(), env);
    }

    // 4. why: live refusal explanation metadata for FDCARE-REF-340.
    {
        let mut why_ext = JsonObject::new();
        why_ext.insert("id", JsonValue::Str("FDCARE-REF-340".to_owned()));
        why_ext.insert("name", JsonValue::Str("ReservedActByAgent".to_owned()));
        why_ext.insert("family", JsonValue::Str("AUTH-SAFE".to_owned()));
        why_ext.insert("recovery", JsonValue::Str("RequestHumanAct".to_owned()));

        let env = EnvelopeBuilder::new("why", EnvelopeStatus::Ok, 0)
            .world(golden_sim_world())
            .anchor(golden_anchor("CELL-CLAIM", 122, b"golden-why-122"))
            .data_extension("why", JsonValue::Object(why_ext))
            .add_next_action(NextAction {
                command: CommandTemplate {
                    program: "fdcare".to_owned(),
                    verb: "robot-docs".to_owned(),
                    argv: vec!["exit-codes".to_owned()],
                },
                why: "view all exit families".to_owned(),
                requires: "none".to_owned(),
            })
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("why".to_owned(), env);
    }

    // 5. world open: refused with real FDCARE-REF-325 (RealClosed, exit 7, fix_cmd = `world list`).
    {
        let ref_325 = catalog
            .raise(
                RefusalCode::new(325).expect("325"),
                RaiseContext::new(
                    "world 'real-prod-001' targets Real lane, which is closed through M4",
                    Locator::resource("world", "real-prod-001"),
                    RefusalBasis::EthicalPolicy,
                ),
            )
            .map_err(|e| EnvelopeError::contract_violation("refusal", e.to_string()))?;

        let mut world_ext = JsonObject::new();
        world_ext.insert("requested", JsonValue::Str("real-prod-001".to_owned()));
        world_ext.insert(
            "allowed_lanes",
            JsonValue::Str("sim,replay,shadow".to_owned()),
        );

        let env = EnvelopeBuilder::new("world open", EnvelopeStatus::Refused, 7)
            .world(golden_sim_world())
            .anchor(golden_anchor("CELL-CLAIM", 123, b"golden-world-open-123"))
            .data_extension("world", JsonValue::Object(world_ext))
            .core_refusal(&ref_325)
            .add_next_action(NextAction {
                command: CommandTemplate {
                    program: "fdcare".to_owned(),
                    verb: "world list".to_owned(),
                    argv: vec![],
                },
                why: "list available Sim, Replay, and Shadow worlds".to_owned(),
                requires: "none".to_owned(),
            })
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("world open".to_owned(), env);
    }

    // 6. world list: list verb returning active Sim worlds with pagination metadata.
    {
        let mut world_ext = JsonObject::new();
        world_ext.insert(
            "worlds",
            JsonValue::Array(vec![JsonValue::Str("W-SIM-M0-GOLDEN".to_owned())]),
        );

        let env = EnvelopeBuilder::new("world list", EnvelopeStatus::Ok, 0)
            .world(golden_sim_world())
            .anchor(golden_anchor("CELL-CLAIM", 124, b"golden-world-list-124"))
            .data_extension("world", JsonValue::Object(world_ext))
            .list_page(ListPage::new(DEFAULT_PAGE_LIMIT, None, None, false)?)
            .add_next_action(NextAction {
                command: CommandTemplate {
                    program: "fdcare".to_owned(),
                    verb: "world open".to_owned(),
                    argv: vec!["W-SIM-M0-GOLDEN".to_owned()],
                },
                why: "bind session to Sim world".to_owned(),
                requires: "none".to_owned(),
            })
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("world list".to_owned(), env);
    }

    // 7. scope status: active M0 allowlist status with real Met Requirement claim.
    {
        let scope_req = EnvelopeClaim::new_requirement(
            "C-SCOPE-M0-01",
            "requirement",
            "workspace:main/Instant",
            "2026-11-30T00:00:00Z",
            EvidenceClass::Derived,
            Color::Green,
            KnowledgeState::Known,
            CalibrationFlag::Uncalibrated,
            EnvelopeRequirementOutcome::SimMet {
                evidence_refs: vec!["EVID-ALLOWLIST-M0".to_owned()],
            },
            EnvelopeClaimProvenance::synthetic(
                vec!["EVID-ALLOWLIST-M0".to_owned()],
                None,
                vec!["L-CORE".to_owned()],
            ),
        );
        let mut scope_ext = JsonObject::new();
        scope_ext.insert("active_milestone", JsonValue::Str("M0".to_owned()));
        scope_ext.insert("gate", JsonValue::Str("GATE-SCOPE-01".to_owned()));

        let env = EnvelopeBuilder::new("scope status", EnvelopeStatus::Ok, 0)
            .world(golden_sim_world())
            .anchor(golden_anchor("CELL-CLAIM", 125, b"golden-scope-status-125"))
            .data_extension("scope", JsonValue::Object(scope_ext))
            .add_claim(scope_req)
            .add_next_action(NextAction {
                command: CommandTemplate {
                    program: "fdcare".to_owned(),
                    verb: "crate contract".to_owned(),
                    argv: vec!["fdcare-cli".to_owned()],
                },
                why: "inspect crate contract headings".to_owned(),
                requires: "none".to_owned(),
            })
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("scope status".to_owned(), env);
    }

    // 8. crate contract: 9-heading contract verification claim.
    {
        let contract_req = EnvelopeClaim::new_requirement(
            "C-CONTRACT-CLI-01",
            "requirement",
            "crate:fdcare-cli/Instant",
            "2026-11-30T00:00:00Z",
            EvidenceClass::Derived,
            Color::Green,
            KnowledgeState::Known,
            CalibrationFlag::Uncalibrated,
            EnvelopeRequirementOutcome::SimMet {
                evidence_refs: vec!["EVID-CONTRACT-FDCARE-CLI".to_owned()],
            },
            EnvelopeClaimProvenance::synthetic(
                vec!["EVID-CONTRACT-FDCARE-CLI".to_owned()],
                None,
                vec!["L-CORE".to_owned()],
            ),
        );
        let mut contract_ext = JsonObject::new();
        contract_ext.insert("crate", JsonValue::Str("fdcare-cli".to_owned()));
        contract_ext.insert("layer", JsonValue::Str("U".to_owned()));
        contract_ext.insert("closure", JsonValue::Str("main".to_owned()));

        let env = EnvelopeBuilder::new("crate contract", EnvelopeStatus::Ok, 0)
            .world(golden_sim_world())
            .anchor(golden_anchor(
                "CELL-CLAIM",
                126,
                b"golden-crate-contract-126",
            ))
            .data_extension("contract", JsonValue::Object(contract_ext))
            .add_claim(contract_req)
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("crate contract".to_owned(), env);
    }

    // 9. stack show: degraded outcome (exit 4, stale mirror warning — never silent exit 0, ADR-SURF-06).
    {
        let mut stack_ext = JsonObject::new();
        stack_ext.insert("toolchain", JsonValue::Str("nightly-2026-08-31".to_owned()));
        stack_ext.insert("asupersync_row", JsonValue::Str("FD-AS-00".to_owned()));
        stack_ext.insert(
            "fallback_active",
            JsonValue::Str("offline-mirror".to_owned()),
        );

        let env = EnvelopeBuilder::new("stack show", EnvelopeStatus::Degraded, 4)
            .world(golden_sim_world())
            .anchor(EnvelopeAnchor {
                heads: vec![AnchorHead {
                    cell: "CELL-CLAIM".to_owned(),
                    seq: 127,
                    digest: Digest32::blake3(b"golden-stack-show-127").to_hex(),
                }],
                as_of: Some("2026-11-30T00:00:00Z".to_owned()),
                freshness: AnchorFreshness::Stale,
            })
            .data_extension("stack", JsonValue::Object(stack_ext))
            .add_warning("MIRROR_STALE", "offline mirror snapshot behind live clock")
            .add_next_action(NextAction {
                command: CommandTemplate {
                    program: "fdcare".to_owned(),
                    verb: "doctor".to_owned(),
                    argv: vec!["--component".to_owned(), "anchor".to_owned()],
                },
                why: "verify anchor separation and substrate health".to_owned(),
                requires: "none".to_owned(),
            })
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("stack show".to_owned(), env);
    }

    // 10. ledger head: anchor heads + Derived Estimated claim.
    {
        let lag_claim = EnvelopeClaim::new_interval(
            "C-LEDGER-LAG-01",
            "duration:ms",
            "cell:CELL-CLAIM/Instant",
            "2026-11-30T00:00:00Z",
            EvidenceClass::Derived,
            Color::Amber,
            KnowledgeState::Estimated,
            FamilyKind::World,
            CalibrationFlag::Uncalibrated,
            Some(&UuTerm::FlipMargin {
                margin_description: "replay lag stays below 1s budget".to_owned(),
            }),
            None,
            Some(0.0),
            Some(12.5),
            "Enclosure",
            EnvelopeClaimProvenance::synthetic(
                vec!["EVID-CELL-CLAIM-128".to_owned()],
                None,
                vec!["L-CORE".to_owned()],
            ),
        )?;
        let mut ledger_ext = JsonObject::new();
        ledger_ext.insert("cell", JsonValue::Str("CELL-CLAIM".to_owned()));
        ledger_ext.insert(
            "head_digest",
            JsonValue::Str(Digest32::blake3(b"golden-ledger-head-128").to_hex()),
        );

        let env = EnvelopeBuilder::new("ledger head", EnvelopeStatus::Ok, 0)
            .world(golden_sim_world())
            .anchor(golden_anchor("CELL-CLAIM", 128, b"golden-ledger-head-128"))
            .data_extension("ledger", JsonValue::Object(ledger_ext))
            .add_claim(lag_claim)
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("ledger head".to_owned(), env);
    }

    // 11. key show: opaque pseudonymous key handle + untrusted fence example.
    {
        let mut key_ext = JsonObject::new();
        key_ext.insert("key_space", JsonValue::Str("TenantDecedentKey".to_owned()));
        key_ext.insert("handle", JsonValue::Str("TDK-SIM-000001".to_owned()));
        key_ext.insert("label", JsonValue::Str("protected-pseudonymous".to_owned()));

        let env = EnvelopeBuilder::new("key show", EnvelopeStatus::Ok, 0)
            .world(golden_sim_world())
            .anchor(golden_anchor("CELL-CUST", 129, b"golden-key-show-129"))
            .data_extension("key", JsonValue::Object(key_ext))
            .untrusted_text(
                "intake_memo",
                "Imported family note (fenced strictly under x-fdcare-untrusted)",
            )
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("key show".to_owned(), env);
    }

    // 12. completions: deterministic shell completion generator metadata (BD-055).
    {
        let mut comp_ext = JsonObject::new();
        comp_ext.insert("shell", JsonValue::Str("bash".to_owned()));
        comp_ext.insert("schema", JsonValue::Str("fdcare.completions/1".to_owned()));
        comp_ext.insert(
            "supported_shells",
            JsonValue::Str("bash,zsh,fish".to_owned()),
        );
        comp_ext.insert(
            "source_registry",
            JsonValue::Str("registries/verbs.toml".to_owned()),
        );

        let env = EnvelopeBuilder::new("completions", EnvelopeStatus::Ok, 0)
            .world(golden_sim_world())
            .anchor(golden_anchor("CELL-CLAIM", 130, b"golden-completions-130"))
            .data_extension("completions", JsonValue::Object(comp_ext))
            .add_next_action(NextAction {
                command: CommandTemplate {
                    program: "fdcare".to_owned(),
                    verb: "robot-docs".to_owned(),
                    argv: vec!["guide".to_owned()],
                },
                why: "inspect concise agent guide generated from registries/verbs.toml".to_owned(),
                requires: "none".to_owned(),
            })
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert("completions".to_owned(), env);
    }

    // 13. atlas reads: synthetic format fixtures for an unavailable provisioned source.
    // This is refusal-format coverage, not evidence of a successful authenticated atlas read.
    // Keep the anchor empty and emit no census counts or invented crossing/ledger digests.
    for (verb, locator, rule) in [
        ("atlas gaps", "gaps", "INV-ATLAS-1-4-11"),
        ("data gaps", "gaps", "INV-ATLAS-1-4-11"),
        ("atlas node show", "atlas node show", "INV-ATLAS-1-2-4-11;INV-TIME-2"),
        ("atlas search", "atlas search", "INV-ATLAS-1-2-4-11;INV-TIME-2"),
    ] {
        let missing_source = catalog
            .raise(
                RefusalCode::new(250).expect("250"),
                RaiseContext::new(
                    "a provisioned atlas input is unavailable",
                    Locator::resource("atlas", locator),
                    RefusalBasis::EpistemicRule {
                        rule: rule.to_owned(),
                    },
                ),
            )
            .map_err(|e| EnvelopeError::contract_violation("refusal", e.to_string()))?;
        let mut refusal = EnvelopeRefusal::from_core_refusal(&missing_source);
        let inspect = CommandTemplate {
            program: "fdcare".to_owned(),
            verb: "why".to_owned(),
            argv: vec!["250".to_owned()],
        };
        refusal.fix_cmd = Some(inspect.clone());
        let next_action = NextAction {
            command: inspect,
            why: refusal.fix_hint.clone(),
            requires: "none".to_owned(),
        };

        let env = EnvelopeBuilder::new(verb, EnvelopeStatus::Refused, 3)
            .world(golden_sim_world())
            .anchor(EnvelopeAnchor::empty(AnchorFreshness::Current, None))
            .refusal(refusal)
            .add_next_action(next_action)
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert(verb.to_owned(), env);
    }

    // 14. demand reads: format coverage for a missing pinned capture.
    // Positive archive reads are covered by filesystem-backed CLI integration tests.
    for (verb, locator, rule) in [
        ("demand revisions", "revisions", "INV-DEMAND-1-2-9"),
        ("demand lanes", "demand lanes", "INV-DEMAND-1-2-4"),
        ("demand vintage list", "demand vintage list", "INV-DEMAND-1-2-4"),
        ("demand show", "demand show", "INV-DEMAND-1-2-4"),
    ] {
        let missing_source = catalog
            .raise(
                RefusalCode::new(250).expect("250"),
                RaiseContext::new(
                    "a pinned demand archive input is unavailable",
                    Locator::resource("demand", locator),
                    RefusalBasis::EpistemicRule {
                        rule: rule.to_owned(),
                    },
                ),
            )
            .map_err(|e| EnvelopeError::contract_violation("refusal", e.to_string()))?;
        let mut refusal = EnvelopeRefusal::from_core_refusal(&missing_source);
        let inspect = CommandTemplate {
            program: "fdcare".to_owned(),
            verb: "why".to_owned(),
            argv: vec!["250".to_owned()],
        };
        refusal.fix_cmd = Some(inspect.clone());
        let next_action = NextAction {
            command: inspect,
            why: refusal.fix_hint.clone(),
            requires: "none".to_owned(),
        };
        let env = EnvelopeBuilder::new(verb, EnvelopeStatus::Refused, 3)
            .world(golden_sim_world())
            .anchor(EnvelopeAnchor::empty(AnchorFreshness::Unknown, None))
            .refusal(refusal)
            .add_next_action(next_action)
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert(verb.to_owned(), env);
    }

    // 15. data reads: refusal-format coverage for unavailable authenticated captures.
    // Positive inspection uses authenticated stores in the CLI integration tests.
    for (verb, locator, rule, detail) in [
        (
            "data rights show", "rights", "ADR-DATA-06;INV-DATA-9",
            "selected capture is absent from the authenticated tape",
        ),
        (
            "data status", "status", "INV-TAPE-1;INV-TIME-2;ADR-DATA-06;INV-DATA-9",
            "an authenticated source-status input is unavailable",
        ),
        (
            "data verify-firewall", "verify-firewall", "GATE-DATA-01;INV-DATA-9",
            "the supplied firewall registry does not match its digest",
        ),
        (
            "ask list", "upstream_asks", "INV-UA-1",
            "registry digest does not match its contents",
        ),
        (
            "public reproduce", "issuer_mirror", "ADR-DATA-04;GATE-PUB-01",
            "the issuer mirror does not match its pinned digest",
        ),
    ] {
        let missing_capture = catalog
            .raise(
                RefusalCode::new(235).expect("235"),
                RaiseContext::new(
                    detail,
                    Locator::resource("data", locator),
                    RefusalBasis::EpistemicRule {
                        rule: rule.to_owned(),
                    },
                ),
            )
            .map_err(|e| EnvelopeError::contract_violation("refusal", e.to_string()))?;
        let mut refusal = EnvelopeRefusal::from_core_refusal(&missing_capture);
        let inspect = CommandTemplate {
            program: "fdcare".to_owned(),
            verb: "why".to_owned(),
            argv: vec!["235".to_owned()],
        };
        refusal.fix_cmd = Some(inspect.clone());
        let next_action = NextAction {
            command: inspect,
            why: refusal.fix_hint.clone(),
            requires: "none".to_owned(),
        };
        let env = EnvelopeBuilder::new(verb, EnvelopeStatus::Refused, 8)
            .world(golden_sim_world())
            .anchor(EnvelopeAnchor::empty(AnchorFreshness::Unknown, None))
            .refusal(refusal)
            .add_next_action(next_action)
            .seal(DeterminismClass::Exact)
            .build()?;
        out.insert(verb.to_owned(), env);
    }

    Ok(out)
}

/// Build the 7 BD-034 format-freeze vectors (`FMT-ENV-1`: minimal, typical_claims,
/// boundary_protected_page, refusal_active_fix, stream_item, stream_summary, legacy_v0_9).
pub fn build_fmt_env_1_freeze_vectors(
    catalog: &RefusalCatalog,
) -> Result<BTreeMap<String, String>, EnvelopeError> {
    let mut vectors = BTreeMap::new();

    // 1. Minimal valid FMT-ENV-1 envelope (unbound world, empty data, sealed).
    let minimal = EnvelopeBuilder::new("capabilities", EnvelopeStatus::Ok, 0)
        .anchor(EnvelopeAnchor::empty(AnchorFreshness::Current, None))
        .seal(DeterminismClass::Exact)
        .build()?;
    vectors.insert(
        "fmt_env_1_minimal.golden.json".to_owned(),
        minimal.to_canonical_json(),
    );

    // 2. Typical envelope with mixed claims (Measured Green + Assumed Indeterminate Requirement).
    let seed = build_m0_seed_verb_envelopes(catalog)?;
    let typical = seed
        .get("doctor")
        .expect("doctor seed envelope")
        .to_canonical_json();
    vectors.insert("fmt_env_1_typical_claims.golden.json".to_owned(), typical);

    // 3. Boundary (>32 KiB input holds + deadlines) yielding valid <=32,768 B page with
    //    page.protected + next_actions[0] + protected_items_omitted.
    let mut holds = Vec::new();
    for i in 0..48usize {
        holds.push(HoldItem {
            kind: if i % 2 == 0 {
                HoldKind::CustodyUnknown
            } else {
                HoldKind::Objection
            },
            id: format!("IL-BND-{i:03}"),
            predicate: format!("boundary_interlock_predicate_{i:03}"),
            clears_on: "ObjectionResolved".to_owned(),
        });
    }
    let mut deadlines = Vec::new();
    for i in 0..48usize {
        deadlines.push(DeadlineItem {
            subject: format!("C-BND-{i:03}"),
            kind: "EmbalmOrRefrigerateBy".to_owned(),
            due: DcInstant::from_secs(1_796_000_000 + (i as i64) * 3600).expect("due"),
            rule: format!("TX-HSC-651-{i:03}"),
            state: DeadlineState::Known,
        });
    }
    let boundary = EnvelopeBuilder::new("doctor", EnvelopeStatus::Ok, 0)
        .world(golden_sim_world())
        .anchor(golden_anchor("CELL-CLAIM", 200, b"golden-boundary-200"))
        .holds(holds)
        .deadlines(deadlines)
        .seal(DeterminismClass::Exact)
        .build()?;
    vectors.insert(
        "fmt_env_1_boundary_protected_page.golden.json".to_owned(),
        boundary.to_canonical_json(),
    );

    // 4. Refusal envelope with active fix_cmd + registry-matched recovery (`world open` 325).
    vectors.insert(
        "fmt_env_1_refusal_active_fix.golden.json".to_owned(),
        seed.get("world open")
            .expect("world open seed")
            .to_canonical_json(),
    );

    // 5 & 6. Framed BatchStream item envelope + terminal StreamSummary envelope (mixed Unknown + refusal -> exit 9).
    let ref_237 = catalog
        .raise(
            RefusalCode::new(237).expect("237"),
            RaiseContext::new(
                "adapter emitted true flag",
                Locator::resource("adapter", "ADAPT-01"),
                RefusalBasis::EpistemicRule {
                    rule: "G-ENV-1".to_owned(),
                },
            ),
        )
        .map_err(|e| EnvelopeError::contract_violation("refusal", e.to_string()))?;
    let mut exec = BatchExecutor::new("STR-FREEZE-001");
    let stream = exec.run(
        &[
            BatchInputItem {
                seq: 1,
                occurrence: "OCC-FREEZE-01".to_owned(),
                builder: EnvelopeBuilder::new("doctor", EnvelopeStatus::Ok, 0)
                    .world(golden_sim_world())
                    .anchor(golden_anchor("CELL-CLAIM", 201, b"golden-stream-1"))
                    .seal(DeterminismClass::Exact),
            },
            BatchInputItem {
                seq: 2,
                occurrence: "OCC-FREEZE-02".to_owned(),
                builder: EnvelopeBuilder::new("doctor", EnvelopeStatus::Refused, 8)
                    .world(golden_sim_world())
                    .anchor(golden_anchor("CELL-CLAIM", 201, b"golden-stream-2"))
                    .core_refusal(&ref_237)
                    .seal(DeterminismClass::Exact),
            },
            BatchInputItem {
                seq: 3,
                occurrence: "OCC-FREEZE-03".to_owned(),
                builder: EnvelopeBuilder::new("doctor", EnvelopeStatus::Unknown, 9)
                    .world(golden_sim_world())
                    .anchor(golden_anchor("CELL-CLAIM", 201, b"golden-stream-3"))
                    .effect_state(EffectState::Unknown)
                    .seal(DeterminismClass::Exact),
            },
        ],
        None,
        None,
    )?;
    vectors.insert(
        "fmt_env_1_stream_item.golden.json".to_owned(),
        stream.items[0].envelope.to_canonical_json(),
    );
    let term_env = stream.build_summary_envelope(
        "doctor",
        Some(golden_sim_world()),
        golden_anchor("CELL-CLAIM", 201, b"golden-stream-summary"),
        Some(DeterminismClass::Exact),
    )?;
    vectors.insert(
        "fmt_env_1_stream_summary.golden.json".to_owned(),
        term_env.to_canonical_json(),
    );

    // 7. Legacy N-1 ("0.9") compatibility golden vector (decodes cleanly to v "1.0").
    let v09_env = EnvelopeBuilder::new("why", EnvelopeStatus::Ok, 0)
        .world(golden_sim_world())
        .anchor(golden_anchor("CELL-CLAIM", 202, b"golden-v09-202"))
        .seal(DeterminismClass::Exact)
        .build()?;
    vectors.insert(
        "fmt_env_1_legacy_v0_9.golden.json".to_owned(),
        v09_env.to_v0_9_wire_json()?,
    );

    Ok(vectors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn m0_seed_verb_envelopes_and_freeze_vectors_validate_cleanly() {
        let catalog = RefusalCatalog::embedded_m0();
        let verbs_toml = include_str!("../../../registries/verbs.toml");
        let active_rows = load_active_m0_verbs_from_toml(verbs_toml).expect("active M0 verbs");
        let known_verbs = load_known_verb_names_from_toml(verbs_toml).expect("known verbs");
        let seed = build_m0_seed_verb_envelopes(catalog).expect("build seed envelopes");
        let freeze = build_fmt_env_1_freeze_vectors(catalog).expect("build freeze vectors");

        let opts = VerifyOptions {
            catalog: Some(catalog),
            known_verbs: Some(&known_verbs),
            require_certificate: true,
            ..VerifyOptions::default()
        };

        // Later active verbs have process-generated fixtures: their tests provision real
        // catalogs or authenticated stores and compare stdout with these exact bytes.
        let mut active = seed;
        for (verb, fixture) in [
            (
                "forecast ledger",
                include_str!("../tests/goldens/envelopes/forecast_ledger.golden.json"),
            ),
            (
                "forecast register",
                include_str!("../tests/goldens/envelopes/forecast_register.golden.json"),
            ),
            (
                "forecast score",
                include_str!("../tests/goldens/envelopes/forecast_score.golden.json"),
            ),
            (
                "world show",
                include_str!("../tests/goldens/envelopes/world_show.golden.json"),
            ),
            (
                "tape show",
                include_str!("../tests/goldens/envelopes/tape_show.golden.json"),
            ),
            (
                "tape status",
                include_str!("../tests/goldens/envelopes/tape_status.golden.json"),
            ),
            (
                "forecast due",
                include_str!("../tests/goldens/envelopes/forecast_due.golden.json"),
            ),
            (
                "forecast lanes",
                include_str!("../tests/goldens/envelopes/forecast_lanes.golden.json"),
            ),
            (
                "forecast resolve",
                include_str!("../tests/goldens/envelopes/forecast_resolve.golden.json"),
            ),
            (
                "triage",
                include_str!("../tests/goldens/envelopes/triage.golden.json"),
            ),
            (
                "next",
                include_str!("../tests/goldens/envelopes/next.golden.json"),
            ),
            (
                "ledger verify",
                include_str!("../tests/goldens/envelopes/ledger_verify.golden.json"),
            ),
            (
                "cas get",
                include_str!("../tests/goldens/envelopes/cas_get.golden.json"),
            ),
            (
                "cas verify",
                include_str!("../tests/goldens/envelopes/cas_verify.golden.json"),
            ),
            (
                "cert show",
                include_str!("../tests/goldens/envelopes/cert_show.golden.json"),
            ),
            (
                "replay",
                include_str!("../tests/goldens/envelopes/replay.golden.json"),
            ),
            (
                "rules show",
                include_str!("../tests/goldens/envelopes/rules_show.golden.json"),
            ),
            (
                "rules coverage",
                include_str!("../tests/goldens/envelopes/rules_coverage.golden.json"),
            ),
            (
                "rules evaluate",
                include_str!("../tests/goldens/envelopes/rules_evaluate.golden.json"),
            ),
            (
                "refclass list",
                include_str!("../tests/goldens/envelopes/refclass_list.golden.json"),
            ),
            (
                "units cards",
                include_str!("../tests/goldens/envelopes/units_cards.golden.json"),
            ),
            (
                "units dialect show",
                include_str!("../tests/goldens/envelopes/units_dialect_show.golden.json"),
            ),
            (
                "calendar show",
                include_str!("../tests/goldens/envelopes/calendar_show.golden.json"),
            ),
            (
                "clock explain",
                include_str!("../tests/goldens/envelopes/clock_explain.golden.json"),
            ),
            (
                "verify",
                include_str!("../tests/goldens/envelopes/verify.golden.json"),
            ),
            (
                "claim show",
                include_str!("../tests/goldens/envelopes/claim_show.golden.json"),
            ),
            (
                "claim why",
                include_str!("../tests/goldens/envelopes/claim_why.golden.json"),
            ),
            (
                "claim trace",
                include_str!("../tests/goldens/envelopes/claim_trace.golden.json"),
            ),
            (
                "claim absence",
                include_str!("../tests/goldens/envelopes/claim_absence.golden.json"),
            ),
            (
                "units show",
                include_str!("../tests/goldens/envelopes/units_show.golden.json"),
            ),
            (
                "units map",
                include_str!("../tests/goldens/envelopes/units_map.golden.json"),
            ),
            (
                "time show",
                include_str!("../tests/goldens/envelopes/time_show.golden.json"),
            ),
            (
                "case show",
                include_str!("../tests/goldens/envelopes/case_show.golden.json"),
            ),
            (
                "case board",
                include_str!("../tests/goldens/envelopes/case_board.golden.json"),
            ),
            (
                "atlas rules list",
                include_str!("../tests/goldens/envelopes/atlas_rules_list.golden.json"),
            ),
            (
                "ops snapshot",
                include_str!("../tests/goldens/envelopes/ops_snapshot.golden.json"),
            ),
            (
                "ops capacity show",
                include_str!("../tests/goldens/envelopes/ops_capacity_show.golden.json"),
            ),
        ] {
            let wire = fixture.strip_suffix('\n').expect("golden ends in newline");
            let env = Envelope::decode_and_verify(wire, &opts)
                .unwrap_or_else(|e| panic!("process fixture '{verb}' failed verification: {e}"));
            assert_eq!(env.verb(), verb);
            assert_eq!(env.to_canonical_json(), wire);
            assert!(
                active.insert(verb.to_owned(), env).is_none(),
                "duplicate {verb}"
            );
        }

        assert_eq!(active.len(), active_rows.len());
        let mut all_files: BTreeMap<String, String> = BTreeMap::new();
        for row in &active_rows {
            let env = active
                .get(&row.name)
                .unwrap_or_else(|| panic!("missing envelope for active M0 verb '{}'", row.name));
            let wire = env.to_canonical_json();
            let decoded = Envelope::decode_and_verify(&wire, &opts)
                .unwrap_or_else(|e| panic!("verb '{}' failed verify: {e}", row.name));
            assert_eq!(decoded, *env);
            all_files.insert(verb_golden_filename(&row.name), wire);
        }

        for (filename, wire) in &freeze {
            let decoded = Envelope::decode_and_verify(wire, &opts)
                .unwrap_or_else(|e| panic!("freeze vector '{filename}' failed verify: {e}"));
            if filename.contains("legacy_v0_9") {
                assert_eq!(decoded.source_version(), EnvelopeVersion::V0_9);
            } else {
                assert_eq!(decoded.to_canonical_json(), *wire);
            }
            all_files.insert(filename.clone(), wire.clone());
        }

        assert!(active_rows.len() >= 12);
        assert_eq!(all_files.len(), active_rows.len() + freeze.len());
    }
}
