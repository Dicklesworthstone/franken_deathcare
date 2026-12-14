//! Rights and exact capture lineage from the existing pinned native archives.
//!
//! Every configured capture authenticates before artifact selection. The native
//! loaders preserve source admission, original inputs, changed-terms holds and
//! acquisition bounds; this read creates no Tape entry or release authority.

use std::collections::BTreeSet;

use fdcare_claim::envelope::{format_dc_instant_rfc3339, parse_json_bounded};
use fdcare_core::ids::{Digest32, TenantId, WorldKind};
use fdcare_core::registry::{DataEncoding, SinkKind};
use fdcare_core::rights::firewall::{LaneLabel, Sensitivity, guard_265_lane_disagreement};
use fdcare_core::rights::native_statcan::STALE_AFTER_DAYS;
use fdcare_core::rights::native_wonder::WonderBasis;
use fdcare_core::rights::source_manifest::{SourceManifest, wire::encode_source_rights_json};
use fdcare_core::rights::{FreshnessState, InputRole, LineageNode, OdblClass, Shape};
use fdcare_core::time::{CivilDate, DcInstant};

use super::demand_source::{self, Configuration, DemandReadProfile};
use super::rights_read::{DISTRIBUTION_TARGETS, distribution_policy, flow_json};
use super::store_read::{ReadError, precise_clock};
use super::{
    AnchorFreshness, CliEnv, CliRegistries, CliResult, DeterminismClass, EnvelopeAnchor,
    EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    NextAction, ParsedArgs, VerbRow, fdcare_cmd, format_trace,
};

const POLICY: &[u8] = b"fdcare:native-rights-read:v1\0complete-pinned-archive;exact-capture-lineage;source-clock;label-only;no-release-authority\0";
const WONDER_INPUTS: &[&str] = &["tsv", "sidecar", "county_catalog", "terms", "source_registry"];
const STATCAN_INPUTS: &[&str] = &["csv", "wds_metadata", "terms", "source_registry"];

fn string(value: impl ToString) -> JsonValue { JsonValue::Str(value.to_string()) }

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut value = JsonObject::new();
    for (key, field) in fields { value.insert(key, field); }
    JsonValue::Object(value)
}

fn artifact_id(raw: &str) -> Result<Digest32, ReadError> {
    let invalid = || ReadError::usage("--artifact requires native:<64 lowercase hex> from a native demand vintage page");
    let hex = raw.strip_prefix("native:").filter(|hex| hex.len() == 64).ok_or_else(invalid)?;
    let digest = Digest32::from_hex(hex).map_err(|_| invalid())?;
    if digest.as_bytes() == &[0; 32] || digest.to_hex() != hex { return Err(invalid()); }
    Ok(digest)
}

struct Evidence {
    manifest: SourceManifest,
    archive: Digest32,
    admission: Digest32,
    verified_bytes: usize,
    retained: usize,
    profile: &'static str,
    lineage: LineageNode,
    input_names: &'static [&'static str],
    latest: Digest32,
    freshness: FreshnessState,
    lane_freshness: FreshnessState,
    clock: JsonValue,
}

/// These are the exact profile nodes already decoded and authenticated by the
/// loaders. Recheck their identity before rendering roles; do not infer a node
/// from a content digest or classify arbitrary downstream derivations.
fn lineage(inputs: &[Digest32], transform: &[u8], pin: Digest32, manifest: &SourceManifest)
    -> Result<LineageNode, ReadError>
{
    let node = LineageNode {
        inputs: inputs.iter().enumerate().map(|(index, &digest)|
            (digest, if index == 0 { InputRole::ValueSource } else { InputRole::Selection })).collect(),
        transform: Digest32::blake3(transform),
        odbl: OdblClass::NotDerived,
    };
    if node.digest() != pin || pin != manifest.rights.lineage {
        return Err(ReadError(235, "authenticated native capture lineage disagrees with its manifest".into()));
    }
    Ok(node)
}

fn wonder(config: Configuration, id: Digest32, at: DcInstant) -> Result<Evidence, ReadError> {
    let loaded = super::demand_native_source::load(config, at)?;
    let absent = || ReadError(235, "selected native WONDER capture is absent from the authenticated archive".into());
    let selected = loaded.archive.snapshot(id).ok_or_else(absent)?;
    let inputs = loaded.captures.get(&id).ok_or_else(absent)?;
    let mut latest = selected;
    let mut retained = 0;
    for pin in loaded.archive.manifest_index() {
        let snapshot = loaded.archive.snapshot(pin).ok_or_else(absent)?;
        if snapshot.metadata().basis == selected.metadata().basis {
            retained += 1;
            // Acquisition time never promotes an older source vintage.
            if (snapshot.metadata().data_vintage, pin) > (latest.metadata().data_vintage, latest.digest()) {
                latest = snapshot;
            }
        }
    }
    let manifest = selected.manifest();
    Ok(Evidence {
        manifest: manifest.clone(), archive: loaded.archive.replay_digest(),
        admission: loaded.admission_registry, verified_bytes: loaded.verified_bytes,
        retained, profile: "native_wonder",
        lineage: lineage(&inputs.inputs, b"fdcare:wonder-native-capture:v1\0", inputs.lineage, manifest)?,
        input_names: WONDER_INPUTS, latest: latest.digest(),
        freshness: manifest.freshness, lane_freshness: latest.manifest().freshness,
        clock: object([
            ("kind", string("DeclaredNativeVintage")),
            ("data_vintage", string(selected.metadata().data_vintage)),
            ("latest_data_vintage", string(latest.metadata().data_vintage)),
            ("basis", string(match selected.metadata().basis {
                WonderBasis::Residence => "Residence", WonderBasis::Occurrence => "Occurrence",
            })),
            ("freshness_basis", string("captured freshness only; no live publication clock or release schedule is established")),
        ]),
    })
}

fn statcan(config: Configuration, id: Digest32, at: DcInstant) -> Result<Evidence, ReadError> {
    let loaded = super::demand_statcan_source::load(config, at)?;
    let absent = || ReadError(235, "selected native StatCan capture is absent from the authenticated archive".into());
    let selected = loaded.archive.snapshot(id).ok_or_else(absent)?;
    let inputs = loaded.captures.get(&id).ok_or_else(absent)?;
    let index = loaded.archive.manifest_index();
    // The archive's primary order is publisher release, then capture instant.
    let latest = loaded.archive.snapshot(*index.last().ok_or_else(absent)?).ok_or_else(absent)?;
    let day = CivilDate::from_unix_days(at.as_micros().div_euclid(86_400_000_000))
        .map_err(|_| ReadError::usage("native StatCan rights observation date is out of range"))?;
    let freshness = |snapshot: &fdcare_world::demand::NativeStatCanSnapshot|
        snapshot.batch().metadata.freshness(day)
            .map_err(|error| ReadError(error.code_num, "native StatCan cube clock is invalid".into()));
    let manifest = selected.manifest();
    let metadata = &selected.batch().metadata;
    Ok(Evidence {
        manifest: manifest.clone(), archive: loaded.archive.replay_digest(),
        admission: loaded.admission_registry, verified_bytes: loaded.verified_bytes,
        retained: index.len(), profile: "native_statcan",
        lineage: lineage(&inputs.inputs, b"fdcare:statcan-native-capture:v1\0", inputs.lineage, manifest)?,
        input_names: STATCAN_INPUTS, latest: latest.digest(),
        freshness: freshness(selected)?, lane_freshness: freshness(latest)?,
        clock: object([
            ("kind", string("CubeEndAge")), ("cube_start", string(metadata.cube_start)),
            ("cube_end", string(metadata.cube_end)),
            ("release_at", string(format_dc_instant_rfc3339(metadata.release_at))),
            ("latest_release_at", string(format_dc_instant_rfc3339(latest.batch().metadata.release_at))),
            ("stale_after_days", string(STALE_AFTER_DAYS)),
            ("freshness_basis", string("calendar age of authenticated cube end; reacquisition does not reset the clock")),
        ]),
    })
}

fn lineage_json(evidence: &Evidence) -> JsonValue {
    object([
        ("format", string("FMT-LINEAGE-1")),
        ("digest", string(evidence.lineage.digest())),
        ("transform", string(evidence.lineage.transform)),
        ("odbl_class", string(evidence.lineage.odbl.as_str())),
        ("verification", string("CanonicalPinnedCaptureInputs")),
        ("inputs", JsonValue::Array(evidence.lineage.inputs.iter().zip(evidence.input_names)
            .enumerate().map(|(index, ((digest, role), name))| object([
                ("position", string(index)), ("name", string(name)),
                ("digest", string(digest)), ("role", string(role.as_str())),
            ])).collect())),
    ])
}

pub(super) fn read(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries, env: &CliEnv,
) -> Result<CliResult, ReadError> {
    if !rest.is_empty() { return Err(ReadError::usage("data rights show takes no positional arguments")); }
    for flag in ["--artifact", "--sink"] {
        if parsed.passed_flags.iter().filter(|value| value.as_str() == flag).count() > 1 {
            return Err(ReadError::usage("rights inspection value flags may only be supplied once"));
        }
    }
    let id = artifact_id(parsed.read_options.get("--artifact")
        .ok_or_else(|| ReadError::usage("data rights show requires --artifact native:<digest>"))?)?;
    let selected_sink = parsed.read_options.get("--sink").map(|value|
        SinkKind::parse(value).ok_or_else(|| ReadError::usage("--sink requires an exact registered destination")))
        .transpose()?;
    let bound = parsed.bound_world.as_ref()
        .ok_or_else(|| ReadError(345, "native rights reads require a bound world".into()))?;
    if bound.world().kind() == WorldKind::Real { return Err(ReadError(325, "Real data rights reads are closed".into())); }
    let tenant = env.get("FDCARE_TENANT").map(TenantId::mint).transpose()
        .map_err(|_| ReadError::usage("FDCARE_TENANT must be a valid tenant identifier"))?
        .map(|tenant| tenant.as_str().to_owned());
    let (at, _) = precise_clock(env)?;
    let config = demand_source::select(env, &parsed.world_id)?;
    let evidence = match config.profile() {
        DemandReadProfile::NativeWonder => wonder(config, id, at)?,
        DemandReadProfile::NativeStatCan => statcan(config, id, at)?,
        DemandReadProfile::Aggregate => return Err(ReadError::usage("native artifacts require a native WONDER or native StatCan archive configuration")),
    };
    let manifest = &evidence.manifest;
    let label = LaneLabel::new(manifest.rights.clone(), Sensitivity::Public);
    let shape = Shape::CountTable;
    let placement = guard_265_lane_disagreement(manifest.lane, &label, shape)
        .map_err(|error| ReadError(error.code_u16(), "stored native lane disagrees with its authenticated rights".into()))?;
    let policy = distribution_policy()?;
    let distribution_digest = Digest32::blake3(DISTRIBUTION_TARGETS.as_bytes());
    let mut rights_bytes = Vec::new();
    manifest.rights.encode_canonical(&mut rights_bytes);
    let rights_digest = Digest32::blake3(&rights_bytes);
    let mut components = String::new();
    encode_source_rights_json(&manifest.rights, &mut components);
    let components = parse_json_bounded(&components, 16 * 1024)
        .map_err(|error| ReadError(error.code(), "cannot encode authenticated native source rights".into()))?;
    let historical = id != evidence.latest;
    let stale = evidence.freshness.is_stale() || evidence.lane_freshness.is_stale();
    let degraded = historical || stale;
    let artifact = format!("native:{id}");
    let mut checks = Vec::new();
    let mut codes = BTreeSet::new();
    let mut text = format!("data rights show: {artifact}\nSource {} / {}; vintage {}; storage {}\nFMT-LINEAGE-1 {}; {} authenticated inputs\n",
        manifest.source_id, manifest.tape_lane, manifest.data_vintage, placement.as_str(),
        evidence.lineage.digest(), evidence.lineage.inputs.len());
    for sink in SinkKind::ALL.into_iter().filter(|sink| selected_sink.is_none_or(|selected| selected == *sink)) {
        for encoding in DataEncoding::ALL {
            let (check, description, code) = flow_json(&label, shape, &policy, sink, encoding);
            checks.push(check); text.push_str(&description);
            if let Some(code) = code { codes.insert(code); }
        }
    }
    let mut identity = POLICY.to_vec();
    for pin in [evidence.archive, evidence.admission, id, evidence.lineage.digest(), rights_digest,
        distribution_digest, *bound.descriptor().data_hash()]
    { identity.extend_from_slice(pin.as_bytes()); }
    identity.extend_from_slice(&at.as_micros().to_le_bytes());
    for partition in [Some(parsed.world_id.as_str()), tenant.as_deref(), parsed.read_options.get("--sink").map(String::as_str)] {
        match partition {
            None => identity.push(0),
            Some(value) => {
                identity.push(1); identity.extend_from_slice(&(value.len() as u64).to_le_bytes());
                identity.extend_from_slice(value.as_bytes());
            }
        }
    }
    let rights = object([
        ("artifact", string(&artifact)), ("components", components), ("rights_digest", string(rights_digest)),
        ("sensitivity", string(label.sensitivity.as_str())),
        ("stored_lane", string(manifest.lane.as_str())), ("derived_storage", string(placement.as_str())),
        ("lane_class", placement.lane_class().map_or(JsonValue::Null, |lane| string(lane.as_str()))),
        ("shape", string(shape.as_str())), ("odbl_class", string(evidence.lineage.odbl.as_str())),
        ("lineage_node", lineage_json(&evidence)),
        ("lineage_scope", string("Exact native capture interpretation and all original inputs; no downstream artifact, ODbL release bundle or public-use ruling is established.")),
        ("flow_checks", JsonValue::Array(checks)),
    ]);
    let as_of = format_dc_instant_rfc3339(at);
    let sources = object([
        ("artifact", string(&artifact)), ("capture_profile", string(evidence.profile)),
        ("source_mode", string("pinned_archive")), ("publisher_witness", string("NotAssessed")),
        ("source_manifests", JsonValue::Array(vec![object([
            ("manifest_digest", string(id)), ("source_id", string(&manifest.source_id)),
            ("lane", string(&manifest.tape_lane)), ("domain", string(&manifest.domain)),
            ("data_vintage", string(&manifest.data_vintage)),
            ("population_vintage", manifest.pop_vintage.as_ref().map_or(JsonValue::Null, string)),
            ("edition", manifest.edition.as_ref().map_or(JsonValue::Null, |edition| object([
                ("source", string(&edition.source)), ("edition", string(&edition.edition)),
            ]))),
            ("captured_at", string(format_dc_instant_rfc3339(manifest.fetched))),
            ("content_digest", string(manifest.cas_blake3)), ("content_sha256", string(manifest.content_sha256)),
            ("terms_sha256", string(manifest.terms_sha256)), ("access", string(manifest.access.as_str())),
            ("freshness_at_capture", string(manifest.freshness.as_str())),
        ])])),
        ("rights", JsonValue::Array(vec![rights])),
        ("archive_digest", string(evidence.archive)), ("anchor_ref", JsonValue::Null),
        ("source_admission_digest", string(evidence.admission)),
        ("verified_original_bytes", string(evidence.verified_bytes)),
        ("retained_lane_captures", string(evidence.retained)),
        ("world_data_digest", string(bound.descriptor().data_hash())),
        ("lane_isolation_digest", string(Digest32::blake3(&identity))),
        ("observed_at", string(&as_of)), ("source_clock", evidence.clock),
        ("distribution_policy_digest", string(distribution_digest)),
        ("distribution_policy", string("CompiledM0TargetsClosed")),
        ("terms_history", string("UnchangedInRetainedHistory")),
        ("terms_refusal_code", JsonValue::Null),
        ("freshness_state", string(if stale { "Stale" } else if historical { "Historical" } else { "Unknown" })),
        ("selected_capture_freshness", string(evidence.freshness.as_str())),
        ("lane_freshness", string(evidence.lane_freshness.as_str())),
        ("selected_is_latest", JsonValue::Bool(!historical)), ("latest_manifest", string(evidence.latest)),
        ("knowledge_coverage", string("All configured manifests and original capture inputs authenticate before selection; source observations and raw terms are withheld.")),
        ("scope", string("Native capture rights and recorded lineage only. Destination checks evaluate labels on the read path; payload release validation, live completeness, publisher authentication and execution authority are not established.")),
    ]);
    let exit = if degraded { 4 } else { 0 };
    let mut builder = EnvelopeBuilder::new(&row.name,
        if degraded { EnvelopeStatus::Degraded } else { EnvelopeStatus::Ok }, exit)
        .world(EnvelopeWorld { kind: bound.world().kind(), instance: bound.world().instance().as_str().to_owned(), tenant })
        .anchor(EnvelopeAnchor::empty(if stale { AnchorFreshness::Stale } else { AnchorFreshness::Unknown }, Some(&as_of)))
        .data_extension("sources", sources);
    for code in codes {
        builder = builder.add_next_action(NextAction { command: fdcare_cmd("why", vec![code.to_string()]),
            why: "explain a destination's label refusal".into(),
            requires: "read only; no export or release is performed".into() });
    }
    if historical { text.push_str("The selected capture is historical; it retains its original rights.\n"); }
    if stale { text.push_str("The selected capture or retained source lane is stale.\n"); }
    text.push_str("All configured original inputs authenticated. Source observations are withheld; label checks do not authorize execution or publication.\n");
    let envelope = builder.seal(DeterminismClass::Exact).build()
        .map_err(|error| ReadError(error.code(), "cannot encode the bounded native rights inspection".into()))?;
    Ok(CliResult { exit_code: exit,
        stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { text },
        stderr: String::new(),
        trace_event: format!("{}\n{{\"event\":\"native_data_rights_read\",\"artifact\":\"{artifact}\",\"archive\":\"{}\",\"rights\":\"{rights_digest}\"}}",
            format_trace(&row.name, exit, None, None, &parsed.world_id, regs.catalog.refusals_digest()), evidence.archive),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_selector_requires_the_complete_canonical_namespace() {
        let pin = Digest32::blake3(b"synthetic native rights selector");
        assert_eq!(artifact_id(&format!("native:{pin}")).unwrap(), pin);
        for raw in [pin.to_hex(), format!("native:{}", pin.to_hex().to_uppercase()),
            format!("native:{}", "0".repeat(64)), format!("native:{pin}:extra"), format!("tape:{pin}")]
        { assert_eq!(artifact_id(&raw).unwrap_err().0, 346); }
    }
}
