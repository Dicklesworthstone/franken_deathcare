//! Rights, sources and recorded lineage of an atlas artifact: the pinned core crossing, a part of
//! it, or an ODbL layer joined to it.
//!
//! The crossing authenticates by the operator's own pins first. The `FMT-LINEAGE-1` node filed
//! beside it is then held to the one its rows call for, so an artifact without its node is refused
//! (266) instead of described. No claim, site or coordinate is printed, and nothing is released.

use std::collections::BTreeSet;

use fdcare_claim::envelope::{format_dc_instant_rfc3339, parse_json_bounded};
use fdcare_core::ids::{Digest32, TenantId, WorldKind};
use fdcare_core::registry::{DataEncoding, SinkKind};
use fdcare_core::rights::assetbase::{ArtifactProvenance, AssetbaseCatalog};
use fdcare_core::rights::firewall::{FirewallRefusal, guard_265_lane_disagreement};
use fdcare_core::rights::lineage::{PublicUse, guard_267_public_use};
use fdcare_core::rights::source_manifest::wire::encode_source_rights_json;
use fdcare_core::rights::{InputRole, Shape};
use fdcare_core::time::DcInstant;
use fdcare_runtime::atlas::{AtlasReadError, open_core, open_odbl, recorded_lineage};

use super::atlas_source::{self, SourceList};
use super::rights_read::{DISTRIBUTION_TARGETS, distribution_policy, flow_json, selected_sink};
use super::store_read::{ReadError, precise_clock};
use super::{
    AnchorFreshness, CliEnv, CliRegistries, CliResult, DeterminismClass, EnvelopeAnchor,
    EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue, NextAction, ParsedArgs,
    VerbRow, fdcare_cmd, format_trace,
};

const POLICY: &[u8] = b"fdcare:atlas-rights-read:v1\0pinned-crossing;recorded-lineage;label-only;no-release-authority\0";
/// Longer lists of sources or inputs are cut here, and say so; their digests cover all of them.
const LISTED: usize = 24;
/// Both layers hold one row for each site.
const SHAPE: Shape = Shape::RecordLevel;

fn string(value: impl ToString) -> JsonValue {
    JsonValue::Str(value.to_string())
}

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut value = JsonObject::new();
    for (key, field) in fields {
        value.insert(key, field);
    }
    JsonValue::Object(value)
}

fn artifact_id(raw: &str) -> Result<Digest32, ReadError> {
    let invalid = || {
        ReadError::usage(
            "--artifact requires atlas:<64 lowercase hex>, the manifest digest of an atlas artifact",
        )
    };
    let hex = raw.strip_prefix("atlas:").ok_or_else(invalid)?;
    let digest = Digest32::from_hex(hex).map_err(|_| invalid())?;
    if digest.as_bytes() == &[0; 32] || digest.to_hex() != hex {
        return Err(invalid());
    }
    Ok(digest)
}

fn unopened(error: AtlasReadError) -> ReadError {
    ReadError(error.code(), error.to_string())
}

fn refused(refusal: FirewallRefusal) -> ReadError {
    ReadError(refusal.code_u16(), refusal.detail)
}

/// An authenticated artifact whose recorded lineage node is its own.
struct Artifact {
    layer: &'static str,
    provenance: ArtifactProvenance,
    content: Digest32,
    rows: usize,
    /// The core an ODbL layer joins.
    core: Option<Digest32>,
    catalog: AssetbaseCatalog,
    producer: Digest32,
    fixture_sources: usize,
}

/// Fixture captures stay in Sim and Replay, and no capture is read before it was made.
fn readable(
    world: WorldKind,
    at: DcInstant,
    fixture_sources: usize,
    latest: DcInstant,
) -> Result<(), ReadError> {
    if fixture_sources != 0 && !matches!(world, WorldKind::Sim | WorldKind::Replay) {
        return Err(ReadError(
            308,
            "fixture atlas sources require a Sim or Replay world".into(),
        ));
    }
    if latest > at {
        return Err(ReadError(
            108,
            "observation time precedes an authenticated atlas source capture".into(),
        ));
    }
    Ok(())
}

fn select(
    env: &CliEnv,
    id: Digest32,
    world: WorldKind,
    at: DcInstant,
) -> Result<Artifact, ReadError> {
    let inputs = atlas_source::load(env)?;
    readable(
        world,
        at,
        inputs.fixture_sources,
        inputs.latest_source_fetched,
    )?;
    let core = open_core(
        &inputs.root,
        inputs.manifest,
        inputs.producer,
        &inputs.catalog,
    )
    .map_err(unopened)?;
    let of_core = if id == inputs.manifest {
        let rows = core.sites().len();
        Some(("Core", core.provenance(), core.content(), rows))
    } else {
        let part = core.parts().iter().find(|part| part.digest() == id);
        part.map(|part| {
            (
                "CorePart",
                part.provenance(),
                part.content(),
                part.site_count(),
            )
        })
    };
    let artifact = if let Some((layer, provenance, content, rows)) = of_core {
        Artifact {
            layer,
            provenance: provenance.clone(),
            content: Digest32::blake3(content),
            rows,
            core: None,
            catalog: inputs.catalog,
            producer: inputs.producer,
            fixture_sources: inputs.fixture_sources,
        }
    } else {
        if env.get("FDCARE_ATLAS_ODBL_SOURCES").is_none() {
            return Err(ReadError::usage(
                "this artifact is not the configured core or a part of it; set FDCARE_ATLAS_ODBL_SOURCES to inspect an ODbL layer joined to that core",
            ));
        }
        let SourceList {
            catalog,
            fixture_sources,
            latest_source_fetched,
        } = atlas_source::load_odbl(env)?;
        readable(world, at, fixture_sources, latest_source_fetched)?;
        let layer =
            open_odbl(&inputs.root, id, inputs.producer, &catalog, &core).map_err(unopened)?;
        Artifact {
            layer: "Odbl",
            provenance: layer.provenance().clone(),
            content: Digest32::blake3(layer.content()),
            rows: layer.by_site().len(),
            core: Some(inputs.manifest),
            catalog,
            producer: inputs.producer,
            fixture_sources,
        }
    };
    let recorded = recorded_lineage(&inputs.root, &artifact.provenance).map_err(unopened)?;
    artifact
        .provenance
        .check_recorded(recorded.as_ref())
        .map_err(refused)?;
    Ok(artifact)
}

fn count(listed: &[JsonValue], total: usize) -> JsonValue {
    object([("listed", string(listed.len())), ("total", string(total))])
}

/// The snapshots the rows use, as the pinned source list has them.
fn sources_json(artifact: &Artifact) -> (Vec<JsonValue>, usize) {
    let used: BTreeSet<Digest32> = artifact
        .provenance
        .inputs()
        .iter()
        .filter(|input| input.role == InputRole::ValueSource)
        .map(|input| input.digest)
        .collect();
    let sources: Vec<_> = artifact
        .catalog
        .sources()
        .values()
        .filter(|source| used.contains(&source.manifest))
        .collect();
    let listed = sources
        .iter()
        .take(LISTED)
        .map(|source| {
            object([
                ("source_id", string(source.source.as_str())),
                ("data_vintage", string(source.vintage.as_str())),
                ("manifest_digest", string(source.manifest)),
                ("access", string(source.access.as_str())),
            ])
        })
        .collect();
    (listed, sources.len())
}

fn lineage_json(provenance: &ArtifactProvenance) -> JsonValue {
    let node = provenance.lineage();
    let inputs: Vec<JsonValue> = provenance
        .inputs()
        .iter()
        .take(LISTED)
        .map(|input| {
            object([
                ("digest", string(input.digest)),
                ("role", string(input.role.as_str())),
                ("licence", string(input.licence.as_str())),
            ])
        })
        .collect();
    object([
        ("format", string("FMT-LINEAGE-1")),
        ("digest", string(node.digest())),
        ("transform", string(node.transform)),
        ("odbl_class", string(node.odbl.as_str())),
        ("verification", string("RecordedNodeEqualsRecomputedInputs")),
        ("input_count", count(&inputs, provenance.inputs().len())),
        ("inputs", JsonValue::Array(inputs)),
    ])
}

fn rights_command(world: &str, artifact: Digest32) -> fdcare_core::refusal::CommandTemplate {
    let args = [
        "--world",
        world,
        "--json",
        "--artifact",
        &format!("atlas:{artifact}"),
    ];
    fdcare_cmd("data rights show", args.map(str::to_owned).to_vec())
}

pub(super) fn read(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
) -> Result<CliResult, ReadError> {
    if !rest.is_empty() {
        return Err(ReadError::usage(
            "data rights show takes no positional arguments",
        ));
    }
    for flag in ["--artifact", "--sink"] {
        let given = parsed
            .passed_flags
            .iter()
            .filter(|passed| passed.as_str() == flag);
        if given.count() > 1 {
            return Err(ReadError::usage(
                "rights inspection value flags may only be supplied once",
            ));
        }
    }
    let id = artifact_id(
        parsed
            .read_options
            .get("--artifact")
            .map_or("", String::as_str),
    )?;
    let sink = selected_sink(parsed)?;
    let bound = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "atlas rights reads require a bound world".into()))?;
    let kind = bound.world().kind();
    if kind == WorldKind::Real {
        return Err(ReadError(325, "Real data rights reads are closed".into()));
    }
    let tenant = env
        .get("FDCARE_TENANT")
        .map(TenantId::mint)
        .transpose()
        .map_err(|_| ReadError::usage("FDCARE_TENANT must be a valid tenant identifier"))?
        .map(|tenant| tenant.as_str().to_owned());
    let (at, _) = precise_clock(env)?;
    let artifact = select(env, id, kind, at)?;
    let provenance = &artifact.provenance;
    let (label, node) = (provenance.label(), provenance.lineage());
    let placement =
        guard_265_lane_disagreement(provenance.lane(), &label, SHAPE).map_err(refused)?;
    // No release bundle can be recorded at M0, so a layer that owes one cannot be released.
    let owed = guard_267_public_use(&PublicUse {
        artifact: node.digest(),
        class: node.odbl,
        label: &label,
        bundle: None,
    });
    if sink == Some(SinkKind::PublicRelease)
        && let Some(refusal) = &owed
    {
        return Err(refused(refusal.clone()));
    }

    let name = format!("atlas:{id}");
    let policy = distribution_policy()?;
    let mut text = format!(
        "data rights show: {name}\n{} layer, {} sites; storage {}; ODbL class {}\nFMT-LINEAGE-1 {} is on file and names these {} inputs\n",
        artifact.layer,
        artifact.rows,
        placement.as_str(),
        node.odbl.as_str(),
        node.digest(),
        node.inputs.len(),
    );
    let mut checks = Vec::new();
    let mut codes = BTreeSet::new();
    codes.extend(owed.as_ref().map(FirewallRefusal::code_u16));
    for sink in SinkKind::ALL
        .into_iter()
        .filter(|one| sink.is_none_or(|selected| selected == *one))
    {
        for encoding in DataEncoding::ALL {
            let (check, line, code) = flow_json(&label, SHAPE, &policy, sink, encoding);
            checks.push(check);
            text.push_str(&line);
            codes.extend(code);
        }
    }
    let mut rights_bytes = Vec::new();
    provenance.rights().encode_canonical(&mut rights_bytes);
    let rights_digest = Digest32::blake3(&rights_bytes);
    let mut components = String::new();
    encode_source_rights_json(provenance.rights(), &mut components);
    let components = parse_json_bounded(&components, 16 * 1024).map_err(|error| {
        ReadError(
            error.code(),
            "cannot encode the joined source rights".into(),
        )
    })?;
    let distribution_digest = Digest32::blake3(DISTRIBUTION_TARGETS.as_bytes());
    let mut identity = POLICY.to_vec();
    for pin in [
        id,
        node.digest(),
        artifact.catalog.digest(),
        artifact.producer,
        rights_digest,
        distribution_digest,
        *bound.descriptor().data_hash(),
    ] {
        identity.extend_from_slice(pin.as_bytes());
    }
    identity.extend_from_slice(&at.as_micros().to_le_bytes());
    let asked = parsed.read_options.get("--sink").map(String::as_str);
    for partition in [Some(parsed.world_id.as_str()), tenant.as_deref(), asked] {
        identity.push(u8::from(partition.is_some()));
        let value = partition.unwrap_or_default();
        identity.extend_from_slice(&(value.len() as u64).to_le_bytes());
        identity.extend_from_slice(value.as_bytes());
    }

    let rights = object([
        ("artifact", string(&name)),
        ("components", components),
        ("rights_digest", string(rights_digest)),
        ("sensitivity", string(label.sensitivity.as_str())),
        ("stored_lane", string(provenance.lane().as_str())),
        ("derived_storage", string(placement.as_str())),
        (
            "lane_class",
            placement
                .lane_class()
                .map_or(JsonValue::Null, |lane| string(lane.as_str())),
        ),
        ("shape", string(SHAPE.as_str())),
        ("odbl_class", string(node.odbl.as_str())),
        ("lineage_node", lineage_json(provenance)),
        (
            "public_use",
            object([
                (
                    "verdict",
                    string(if owed.is_some() {
                        "Refuse"
                    } else {
                        "BundleNotRequired"
                    }),
                ),
                (
                    "refusal_code",
                    owed.as_ref()
                        .map_or(JsonValue::Null, |refusal| string(refusal.code_u16())),
                ),
                (
                    "guard",
                    owed.as_ref()
                        .map_or(JsonValue::Null, |refusal| string(refusal.guard)),
                ),
                ("release_bundle", JsonValue::Null),
            ]),
        ),
        ("flow_checks", JsonValue::Array(checks)),
    ]);
    let as_of = format_dc_instant_rfc3339(at);
    let (manifests, total) = sources_json(&artifact);
    let sources = object([
        ("artifact", string(&name)),
        ("capture_profile", string("AtlasCrossing")),
        ("layer", string(artifact.layer)),
        ("content_digest", string(artifact.content)),
        ("catalog_digest", string(artifact.catalog.digest())),
        ("producer", string(artifact.producer)),
        ("row_count", string(artifact.rows)),
        (
            "core_artifact",
            artifact
                .core
                .map_or(JsonValue::Null, |core| string(format!("atlas:{core}"))),
        ),
        ("source_count", count(&manifests, total)),
        ("source_manifests", JsonValue::Array(manifests)),
        ("fixture_sources", string(artifact.fixture_sources)),
        ("rights", JsonValue::Array(vec![rights])),
        ("anchor_ref", JsonValue::Null),
        ("world_data_digest", string(bound.descriptor().data_hash())),
        ("lane_isolation_digest", string(Digest32::blake3(&identity))),
        ("observed_at", string(&as_of)),
        ("distribution_policy_digest", string(distribution_digest)),
        ("distribution_policy", string("CompiledM0TargetsClosed")),
        ("freshness_state", string("Unknown")),
        (
            "scope",
            string(
                "Recorded lineage, joined source rights and label checks of this artifact only. Its claims are read by the atlas commands; no payload is released, and no legal ruling, live completeness or execution authority is established.",
            ),
        ),
    ]);
    let mut builder = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld {
            kind,
            instance: bound.world().instance().as_str().to_owned(),
            tenant,
        })
        .anchor(EnvelopeAnchor::empty(
            AnchorFreshness::Unknown,
            Some(&as_of),
        ))
        .data_extension("sources", sources);
    builder = builder.add_next_action(if let Some(core) = artifact.core {
        NextAction {
            command: rights_command(&parsed.world_id, core),
            why: "inspect the core this layer joins".into(),
            requires: "the same provisioned atlas".into(),
        }
    } else {
        let args = ["--world", &parsed.world_id, "--json"];
        NextAction {
            command: fdcare_cmd("atlas gaps", args.map(str::to_owned).to_vec()),
            why: "count what the configured atlas knows and does not know".into(),
            requires: "the same provisioned atlas and its claim ledger".into(),
        }
    });
    for code in codes {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("why", vec![code.to_string()]),
            why: "explain a label or release refusal".into(),
            requires: "read only; no export or release is performed".into(),
        });
    }
    if owed.is_some() {
        text.push_str("Public use of this layer needs its ODbL release bundle, and none is recorded (FDCARE-REF-267).\n");
    }
    if artifact.fixture_sources != 0 {
        text.push_str(&format!(
            "Source provenance: {} explicitly labelled synthetic fixture sources.\n",
            artifact.fixture_sources
        ));
    }
    text.push_str(
        "Rights and lineage only. Label checks do not authorize execution or publication.\n",
    );
    let envelope = builder
        .seal(DeterminismClass::Exact)
        .build()
        .map_err(|error| {
            ReadError(
                error.code(),
                "cannot encode the bounded atlas rights".into(),
            )
        })?;
    let dispatch = format_trace(
        &row.name,
        0,
        None,
        None,
        &parsed.world_id,
        regs.catalog.refusals_digest(),
    );
    Ok(CliResult {
        exit_code: 0,
        stdout: if parsed.json_mode {
            format!("{}\n", envelope.to_canonical_json())
        } else {
            text
        },
        stderr: String::new(),
        trace_event: format!(
            "{dispatch}\n{{\"event\":\"atlas_data_rights_read\",\"artifact\":\"{name}\",\"lineage\":\"{}\",\"rights\":\"{rights_digest}\"}}",
            node.digest()
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selector_is_one_canonical_manifest_digest() {
        let pin = Digest32::blake3(b"synthetic atlas artifact");
        assert_eq!(artifact_id(&format!("atlas:{pin}")).unwrap(), pin);
        for raw in [
            pin.to_hex(),
            format!("atlas:{}", pin.to_hex().to_uppercase()),
            format!("atlas:{}", "0".repeat(64)),
            format!("atlas:{pin}:extra"),
            format!("native:{pin}"),
            "atlas:".to_owned(),
        ] {
            assert_eq!(artifact_id(&raw).unwrap_err().0, 346, "{raw}");
        }
    }

    #[test]
    fn fixtures_and_later_captures_are_kept_out_of_the_wrong_world_and_time() {
        let at = |seconds| DcInstant::from_secs(seconds).unwrap();
        for world in [WorldKind::Sim, WorldKind::Replay] {
            assert!(readable(world, at(10), 1, at(10)).is_ok());
        }
        assert!(readable(WorldKind::Shadow, at(10), 0, at(9)).is_ok());
        assert_eq!(
            readable(WorldKind::Shadow, at(10), 1, at(9)).unwrap_err().0,
            308
        );
        assert_eq!(
            readable(WorldKind::Sim, at(10), 1, at(11)).unwrap_err().0,
            108
        );
    }
}
