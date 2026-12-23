//! Read-only rights inspection of retained Tape captures, pinned native captures and atlas artifacts.
//!
//! The artifact selector identifies a committed capture, not arbitrary CAS bytes.
//! Source policy, original manifest, payload and terms are verified at one closed
//! world/tenant anchor. Flow results concern labels only: they do not verify a
//! release view, declassify data, authorize execution or publish any source rows.
//! Explicit native and atlas selectors dispatch to their own readers before a
//! Tape store is opened.

use fdcare_claim::envelope::{format_dc_instant_rfc3339, parse_json_bounded};
use fdcare_core::ids::WorldKind;
use fdcare_core::registry::{
    DataEncoding, DataPath, Milestone, SinkKind, load_distribution_targets, parse_toml,
};
use fdcare_core::rights::firewall::{
    DistributionPolicy, FirewallVerdict, Flow, FlowCheck, LaneLabel, Sensitivity,
    evaluate_flow, guard_265_lane_disagreement,
};
use fdcare_core::rights::source_manifest::wire::encode_source_rights_json;
use fdcare_core::rights::vintage::{MAX_MANIFEST_BYTES, SourceManifest, source_policy};
use fdcare_core::rights::{FreshnessState, LicenceLane, Shape, TermsStatus};
use fdcare_core::time::Duration;
use fdcare_ledger::ledger::{CellId, LedgerReader, VecTraceSink};
use fdcare_ledger::source_resolver::VerifiedSourceCapture;
use fdcare_ledger::tape::{LaneState, StalenessMonitor, TapeEntryId, TapeRegistry};

use super::store_read::{ReadError, precise_clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    Locator, NextAction, ParsedArgs, RaiseContext, RefusalBasis, RefusalCode, VerbRow,
    build_refusal_cli_result, fdcare_cmd, format_trace,
};

pub(super) const DISTRIBUTION_TARGETS: &str = include_str!("../../../registries/distribution_targets.toml");
const POLICY: &[u8] = b"fdcare:data-rights-read:v2\0authenticated-capture;retained-source-terms;label-only;read-path;no-release-authority";

fn string(value: impl ToString) -> JsonValue {
    JsonValue::Str(value.to_string())
}

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut value = JsonObject::new();
    for (name, field) in fields { value.insert(name, field); }
    JsonValue::Object(value)
}

pub(super) fn handle(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, as_of: &str,
) -> CliResult {
    let mut sink = VecTraceSink::new();
    let mut result = match read(row, rest, parsed, regs, env, &mut sink) {
        Ok(result) => result,
        Err(ReadError(code, detail)) => {
            let refusal = regs.catalog.raise(
                RefusalCode::new(code).expect("registered rights read refusal"),
                RaiseContext::new(detail, Locator::resource("data", "rights"),
                    RefusalBasis::EpistemicRule { rule: "ADR-DATA-06;INV-DATA-9".into() }),
            ).expect("rights read refusal is active at M0");
            build_refusal_cli_result(&regs.catalog, &row.name, Some(&parsed.world_id), as_of,
                &refusal, Some(if code == 346 {
                    fdcare_cmd("data rights show", vec!["--help".into()])
                } else { fdcare_cmd("why", vec![code.to_string()]) }), parsed.json_mode, None)
        }
    };
    for event in &sink.events {
        result.trace_event.push('\n');
        result.trace_event.push_str(&event.to_jsonl());
    }
    result
}

fn artifact_id(raw: &str) -> Result<TapeEntryId, ReadError> {
    let invalid = || ReadError::usage("--artifact requires an exact tape:<64 lowercase hex> ID from tape show");
    if raw.len() != 69 { return Err(invalid()); }
    let hex = raw.strip_prefix("tape:").ok_or_else(invalid)?;
    let digest = Digest32::from_hex(hex).map_err(|_| invalid())?;
    if digest.as_bytes() == &[0; 32] || digest.to_hex() != hex { return Err(invalid()); }
    Ok(TapeEntryId::from_digest(digest))
}

pub(super) fn distribution_policy() -> Result<DistributionPolicy, ReadError> {
    let invalid = || ReadError(248, "compiled distribution policy is invalid".into());
    let document = parse_toml(DISTRIBUTION_TARGETS).map_err(|_| invalid())?;
    let targets = load_distribution_targets(&document, Milestone::M0).map_err(|_| invalid())?;
    // An absent target is closed, never a wildcard. M0 has no distribution authority.
    if !targets.is_empty() {
        return Err(ReadError(259, "M0 distribution targets must remain closed under ODR-07".into()));
    }
    Ok(DistributionPolicy::from_targets(&targets))
}

pub(super) fn selected_sink(parsed: &ParsedArgs) -> Result<Option<SinkKind>, ReadError> {
    parsed.read_options.get("--sink").map(|value| {
        SinkKind::parse(value).ok_or_else(|| ReadError::usage(
            "--sink requires fixture, fa_outbox, mcp_payload, log, error_text, agent_context, public_release or upstream_patch"))
    }).transpose()
}

fn shape(manifest: &SourceManifest) -> Shape {
    if manifest.lane == LicenceLane::WonderSuppressed { Shape::CountTable } else { Shape::Matrix }
}

fn source_json(capture: &VerifiedSourceCapture) -> JsonValue {
    let manifest = &capture.manifest;
    object([
        ("entry_id", string(capture.entry.entry_id)),
        ("record_digest", string(capture.entry.record_digest)),
        ("sequence", string(capture.entry.seq)),
        ("source_id", string(&manifest.source_id)),
        ("registered_source", string(capture.entry.entry.source.as_str())),
        ("resolver_lane", string(&manifest.resolver_lane)),
        ("adapter", string(&manifest.adapter)),
        ("manifest_digest", string(capture.entry.entry.manifest_digest)),
        ("content_digest", string(manifest.content_digest)),
        ("terms_digest", string(manifest.terms_digest)),
        ("content_sha256", string(manifest.content_sha256)),
        ("terms_sha256", string(manifest.terms_sha256)),
        ("endpoint_digest", string(Digest32::blake3(manifest.endpoint_url.as_bytes()))),
        ("data_vintage", string(&manifest.data_vintage)),
        ("population_vintage", manifest.pop_vintage.as_ref().map_or(JsonValue::Null, string)),
        ("edition", manifest.edition.as_ref().map_or(JsonValue::Null, string)),
        ("captured_us", string(manifest.fetched.as_micros())),
        ("release_available_lo_us", string(manifest.release_available_lo.as_micros())),
        ("access", string(manifest.access.as_str())),
        ("freshness_at_capture", string(manifest.freshness.as_str())),
    ])
}

fn dependencies(capture: &VerifiedSourceCapture) -> JsonValue {
    JsonValue::Array([
        ("Manifest", capture.entry.entry.manifest_digest),
        ("SourceContent", capture.manifest.content_digest),
        ("Terms", capture.manifest.terms_digest),
    ].into_iter().map(|(role, digest)| object([
        ("role", string(role)),
        ("digest", string(digest)),
        ("verification", string("DigestAndCommittedDependency")),
    ])).collect())
}

pub(super) fn flow_json(
    label: &LaneLabel, shape: Shape, policy: &DistributionPolicy,
    sink: SinkKind, encoding: DataEncoding,
) -> (JsonValue, String, Option<u16>) {
    let verdict = evaluate_flow(&FlowCheck::new(label, shape,
        Flow::new(sink, encoding, DataPath::Read), policy));
    let (name, code, guard) = match &verdict {
        FirewallVerdict::Allow => ("Allow", None, None),
        FirewallVerdict::Refuse(refusal) => ("Refuse", Some(refusal.code_u16()), Some(refusal.guard)),
    };
    let description = match code {
        Some(code) => format!("{} / {}: label refuses FDCARE-REF-{code}\n", sink.as_str(), encoding.as_str()),
        None => format!("{} / {}: label check passes; payload and release validation remain required\n", sink.as_str(), encoding.as_str()),
    };
    (object([
        ("sink", string(sink.as_str())),
        ("encoding", string(encoding.as_str())),
        ("path", string(DataPath::Read.as_str())),
        ("label_verdict", string(name)),
        ("refusal_code", code.map_or(JsonValue::Null, string)),
        ("guard", guard.map_or(JsonValue::Null, string)),
        ("payload_checked", JsonValue::Bool(false)),
        ("release_view_verified", JsonValue::Bool(false)),
        ("execution_authorized", JsonValue::Bool(false)),
    ]), description, code)
}

fn read(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, trace: &mut VecTraceSink,
) -> Result<CliResult, ReadError> {
    if !rest.is_empty() {
        return Err(ReadError::usage("data rights show takes --artifact, without positional arguments"));
    }
    let raw = parsed.read_options.get("--artifact")
        .ok_or_else(|| ReadError::usage("data rights show requires --artifact tape:<digest>, native:<manifest-digest> or atlas:<manifest-digest>"))?;
    if raw.starts_with("native:") {
        return super::rights_native::read(row, rest, parsed, regs, env);
    }
    if raw.starts_with("atlas:") {
        return super::rights_atlas::read(row, rest, parsed, regs, env);
    }
    let id = artifact_id(raw)?;
    let selected_sink = selected_sink(parsed)?;
    let bound = parsed.bound_world.as_ref()
        .ok_or_else(|| ReadError(345, "data rights show requires a bound world".into()))?;
    if bound.world().kind() == WorldKind::Real {
        return Err(ReadError(325, "Real data rights reads are closed".into()));
    }
    let (mut store, cells) = read_store(env, bound.world())?;
    if !cells.contains(&CellId::Tape) {
        return Err(ReadError(235, "CELL-TAPE is not provisioned".into()));
    }
    let (anchor, available_us) = LedgerReader::new(bound.world().kind())
        .snapshot_closed_anchor_with_availability(&mut store, &cells, trace)
        .map_err(|e| ReadError(e.code(), "cannot authenticate the complete rights read anchor".into()))?;
    let (now, _) = precise_clock(env)?;
    if available_us.is_some_and(|upper| upper > i128::from(now.as_micros())) {
        return Err(ReadError(234, "committed evidence lies after the rights read clock".into()));
    }
    let tape = TapeRegistry::open_at_anchor(&mut store, bound.world().kind(), &anchor, trace)
        .map_err(|e| ReadError(e.code(), "cannot authenticate the rights capture history".into()))?;
    if tape.get_entry(id).is_none() {
        return Err(ReadError(235, "selected capture is absent from the authenticated tape".into()));
    }
    let (capture, terms_changed) = super::data_status::rights_history(&store, &tape, id, now)?;
    let latest = tape.latest_entry(&capture.entry.entry.lane)
        .ok_or_else(|| ReadError(235, "selected capture has no authenticated source lane".into()))?;
    if latest.entry.captured > now {
        return Err(ReadError(234, "latest source capture is later than the rights read clock".into()));
    }
    let latest_selected = latest.entry_id == id;
    let source = source_policy(&capture.manifest.source_id, &capture.manifest.resolver_lane)
        .map_err(|e| ReadError(e.code(), e.to_string()))?;
    let seconds = i64::try_from(capture.manifest.max_age_seconds.min(source.max_age_seconds))
        .map_err(|_| ReadError(248, "invalid source freshness bound".into()))?;
    let monitor = StalenessMonitor::new(Duration::from_secs(seconds)
        .map_err(|_| ReadError(248, "invalid source freshness bound".into()))?)
        .map_err(|e| ReadError(e.code(), "invalid source freshness monitor".into()))?;
    let selected_freshness = monitor.evaluate_for_lane(&capture.entry.entry.lane,
        capture.manifest.release_available_lo, &capture.entry.entry.lane_state, now);
    let lane_status = tape.tape_status(&capture.entry.entry.lane, now, monitor, trace);
    let historical_or_stale = !latest_selected
        || !matches!(&selected_freshness, LaneState::Live)
        || !matches!(&lane_status.state, LaneState::Live)
        || !matches!(capture.manifest.freshness, FreshnessState::Current);
    let degraded = historical_or_stale || terms_changed;

    let policy = distribution_policy()?;
    let mut label = LaneLabel::new(capture.manifest.rights.clone(), Sensitivity::Public);
    let shape = shape(&capture.manifest);
    let placement = guard_265_lane_disagreement(capture.manifest.lane, &label, shape)
        .map_err(|e| ReadError(e.code_u16(), "stored source lane disagrees with its authenticated rights".into()))?;
    let mut rights_bytes = Vec::new();
    capture.manifest.rights.encode_canonical(&mut rights_bytes);
    let rights_digest = Digest32::blake3(&rights_bytes);
    let mut label_json = String::new();
    encode_source_rights_json(&capture.manifest.rights, &mut label_json);
    let label_json = parse_json_bounded(&label_json, MAX_MANIFEST_BYTES)
        .map_err(|e| ReadError(e.code(), "cannot represent authenticated source rights".into()))?;
    let mut checks = Vec::new();
    let mut next_codes = std::collections::BTreeSet::new();
    let mut text = format!("data rights show: {id}\nSource {} / {}; vintage {}; storage {}\n",
        capture.manifest.source_id, capture.manifest.resolver_lane,
        capture.manifest.data_vintage, placement.as_str());
    if terms_changed {
        // Preserve captured rights and placement above. For a present-day flow
        // check, the retained disagreement cannot establish confirmation.
        // Joining keeps an existing hold and lets the firewall order refusals.
        label.rights.terms = label.rights.terms.join(TermsStatus::Unconfirmed);
        next_codes.insert(260);
        text.push_str("Source terms changed in retained history. Review is required before downstream use (FDCARE-REF-260).\n");
    }
    for sink in SinkKind::ALL.into_iter().filter(|sink| selected_sink.is_none_or(|selected| selected == *sink)) {
        for encoding in DataEncoding::ALL {
            let (check, line, code) = flow_json(&label, shape, &policy, sink, encoding);
            checks.push(check);
            text.push_str(&line);
            if let Some(code) = code { next_codes.insert(code); }
        }
    }
    let anchor_ref = anchor.to_anchor_ref()
        .map_err(|e| ReadError(e.code(), "cannot bind the rights read anchor".into()))?;
    let distribution_digest = Digest32::blake3(DISTRIBUTION_TARGETS.as_bytes());
    let mut identity = POLICY.to_vec();
    for digest in [anchor_ref.as_digest(), id.as_digest(), rights_digest, distribution_digest,
        *bound.descriptor().data_hash()] {
        identity.extend_from_slice(digest.as_bytes());
    }
    for partition in [parsed.world_id.as_str(), store.identity().tenant().as_str()] {
        identity.extend_from_slice(&(partition.len() as u64).to_le_bytes());
        identity.extend_from_slice(partition.as_bytes());
    }
    let mut rights = JsonObject::new();
    rights.insert("artifact", string(id));
    rights.insert("components", label_json);
    rights.insert("rights_digest", string(rights_digest));
    rights.insert("sensitivity", string(label.sensitivity.as_str()));
    rights.insert("stored_lane", string(capture.manifest.lane.as_str()));
    rights.insert("derived_storage", string(placement.as_str()));
    rights.insert("lane_class", placement.lane_class().map_or(JsonValue::Null, |lane| string(lane.as_str())));
    rights.insert("shape", string(shape.as_str()));
    rights.insert("odbl_class", JsonValue::Null);
    rights.insert("lineage_node", JsonValue::Null);
    rights.insert("lineage_scope", string("The aggregate profile authenticates the source capture reference; it carries no FMT-LINEAGE-1 derivation node or ODbL release bundle."));
    rights.insert("flow_checks", JsonValue::Array(checks));
    let sources = object([
        ("artifact", string(id)),
        ("capture_profile", string("OperatorProvidedAggregate")),
        ("publisher_witness", string("NotAssessed")),
        ("source_manifests", JsonValue::Array(vec![source_json(&capture)])),
        ("rights", JsonValue::Array(vec![JsonValue::Object(rights)])),
        ("authenticated_dependencies", dependencies(&capture)),
        ("anchor_ref", string(anchor_ref)),
        ("world_data_digest", string(bound.descriptor().data_hash())),
        ("lane_isolation_digest", string(Digest32::blake3(&identity))),
        ("distribution_policy_digest", string(distribution_digest)),
        ("distribution_policy", string("CompiledM0TargetsClosed")),
        ("freshness_state", string(if historical_or_stale { "HistoricalOrStale" } else { "WithinAvailabilityBound" })),
        ("terms_history", string(if terms_changed { "ChangedForSource" } else { "UnchangedInRetainedHistory" })),
        ("terms_refusal_code", if terms_changed { string(260) } else { JsonValue::Null }),
        ("selected_capture_freshness", string(selected_freshness.label())),
        ("lane_freshness", string(lane_status.state.label())),
        ("selected_is_latest", JsonValue::Bool(latest_selected)),
        ("latest_entry", string(latest.entry_id)),
        ("knowledge_coverage", string("Authenticated capture rights and provenance only; source observations and raw terms are not emitted.")),
        ("scope", string("Label inspection only. A Derived verdict does not establish a derived artifact, a valid release view, lineage completeness, publisher authentication, legal compliance, or execution authority.")),
    ]);
    if historical_or_stale { text.push_str("This historical or stale capture retains its original rights.\n"); }
    text.push_str("Authenticated capture metadata only. Source observations are withheld. Label checks do not authorize execution or publication.\n");
    let exit = if degraded { 4 } else { 0 };
    let mut builder = EnvelopeBuilder::new(&row.name,
        if degraded { EnvelopeStatus::Degraded } else { EnvelopeStatus::Ok }, exit)
        .world(EnvelopeWorld { kind: bound.world().kind(),
            instance: bound.world().instance().as_str().to_owned(),
            tenant: Some(store.identity().tenant().as_str().to_owned()) })
        .anchor(EnvelopeAnchor { heads: anchor.0.iter().map(|(cell, seq, digest)| AnchorHead {
            cell: cell.canonical_id().to_owned(), seq: *seq, digest: digest.to_hex(),
        }).collect(), as_of: Some(format_dc_instant_rfc3339(now)), freshness: AnchorFreshness::Current })
        .data_extension("sources", sources);
    for code in next_codes {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("why", vec![code.to_string()]),
            why: if code == 260 && terms_changed {
                "review the change in retained source terms before downstream use".into()
            } else {
                "explain a destination's label refusal".into()
            },
            requires: "read only; no export or release is performed".into(),
        });
    }
    let envelope = builder.seal(DeterminismClass::Exact).build()
        .map_err(|e| ReadError(e.code(), "cannot encode the bounded rights inspection".into()))?;
    Ok(CliResult { exit_code: exit,
        stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { text },
        stderr: String::new(), trace_event: format!("{}\n{{\"event\":\"data_rights_read\",\"artifact\":\"{id}\",\"rights\":\"{rights_digest}\"}}",
            format_trace(&row.name, exit, None, None, &parsed.world_id, regs.catalog.refusals_digest())) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_selector_is_canonical_and_never_an_ambiguous_cas_digest() {
        let digest = Digest32::blake3(b"synthetic-rights-artifact");
        assert_eq!(artifact_id(&format!("tape:{digest}")).unwrap().as_digest(), digest);
        for raw in [digest.to_hex(), format!("tape:{}", digest.to_hex().to_uppercase()),
            format!("tape:{}", "0".repeat(64)), format!("tape:{digest}:extra")] {
            assert_eq!(artifact_id(&raw).unwrap_err().0, 346);
        }
    }

    #[test]
    fn compiled_m0_distribution_policy_is_explicitly_closed() {
        assert!(distribution_policy().unwrap().is_closed());
    }
}
