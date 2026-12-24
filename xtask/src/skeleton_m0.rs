//! Offline `e2e:skeleton-m0` driver for the Walking Skeleton v0 on stubs (`BD-226`, plan §39.1,
//! §35.6, `WP-38`).
//!
//! `xtask` never links `fdcare-runtime` (`INV-CX-1`, `GATE-SUB-01`), so `seed-and-run` executes
//! all eight architectural stages inside the sealed Sim world `sim:W-skel-m0` via the never-shipped
//! `fdcare-lab --skeleton-m0-run` binary. Subsequent steps drive the real `fdcare` CLI against that
//! partition (`world open`, `ops snapshot`, `case show`, `replay <cert>`, `ledger head`,
//! `rules show`, `act attest` negative `524`, `next` proposing `0` reserved acts), verify the
//! non-CLI kernel negatives (`205 AssertionCannotChangeState`, `126 UnilateralCustodyLeg` + `127`
//! escalation to `CustodyUnknown`), verify read-only partition invariance, and emit the final
//! demonstration receipt (`demonstration=true`, `replaces_machinery_gate=false`,
//! `law_class="Synthetic"`, `consumer_facing_bytes=0`).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_claim::claim::{
    Claim, ClaimConfidentiality, LeafClaimInput, LeafEvidenceSource, Producer, ProvenanceNode,
    SensitivityTier, Validity,
};
use fdcare_claim::guards::{RegisterUpdateEvidence, guard_register_state_transition};
use fdcare_claim::lift::epistemic::{AoaStatus, AssertionSource, EpistemicStatus};
use fdcare_claim::measurand::{Bound, IntervalKind, MeasurandFamily, Representation};
use fdcare_claim::refusal::ClaimRefusalCode;
use fdcare_claim::support::{Additivity, ExtBy, QtySpec, Support, SupportUnit, TemporalSupport};
use fdcare_core::ids::{
    CaseId, Digest32, MeasurandId, OccurrenceId, OperatorId, RemainsUnitId, ResourceId, RoleId,
    SessionId, SiteId, SubjectId, TagDigest, TenantDecedentKey, TenantId, VintageRef,
    WorldInstance, WorldKind, WorldRef,
};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::rights::SourceRights;
use fdcare_core::time::{DcInstant, Interval, RecordRef, TemporalStamp};
use fdcare_world::custody::{
    BilateralCustodyLedger, BilateralCustodyState, CUSTODY_HARM_MARGIN, CustodyRefusal,
    GiveLegEvidence, NoopCustodyTraceSink,
};
use fdcare_world::registers::{CustodyLocation, ProviderCaseId, RemainsForm};

use crate::e2e::{Expect, JsonValue, PathPat, RefusalCode, Script, Step, parse_json};

/// Catalog world provisioned by `fdcare-lab --skeleton-m0-run`.
pub const WORLD: &str = "sim:W-skel-m0";
const TENANT: &str = "operator-skel-m0";
const DIR: &str = "skeleton-m0";
/// Deterministic `2026-12-01T12:00:00Z` clock for every `fdcare` invocation.
const EPOCH: &str = "1796126400";
/// Relative path of the CLI decision trace inside the e2e sandbox.
pub const TRACE_LOG: &str = "skeleton-m0/fdcare-trace.jsonl";

const USAGE: &str = "Usage: xtask skeleton-m0-fixture <seed-and-run|world-open|head-baseline|ops-snapshot|case-show|stage-1-first-call|stage-2-reservation|stage-3-modeled-human-act|stage-4-custody-movement|stage-5-service-completion|stage-6-cash-and-obligation|stage-7-immutable-replay|rules-show-synthetic|stage-8-receipt|neg-agent-reserved-act|neg-cli-reserved-act-524|neg-next-zero-reserved|neg-one-leg-custody|head-after|audit>\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn comparison_inputs() -> [(&'static str, String); 5] {
    use fdcare_core::ids::{EditionId, TrustId};
    use fdcare_core::money::FaUnitRef;
    use fdcare_world::registers::{RegisterPayload, TrustEvent, TrustKindTag};

    let terms = |role| {
        RegisterPayload::Trust(TrustEvent::EstablishTrust {
            trust: TrustId::mint(22601),
            kind: TrustKindTag::PreneedFuneral,
            site: SiteId::mint(10),
            edition: EditionId::mint("US-TX-PRENEED-2026-SYNTH").expect("synthetic edition"),
            trustee_role: RoleId::mint(role).expect("synthetic trustee"),
            currency: FaUnitRef::usd(),
            at: DcInstant::from_secs(1_796_108_400).expect("07:00 Sim time"),
        })
        .digest()
        .to_hex()
    };
    [
        ("comparison", "full".into()),
        (
            "comparison_revision",
            Digest32::blake3(include_bytes!("../../crates/fdcare-runtime/lab/skeleton_m0.rs")).to_hex(),
        ),
        ("rejected_cell", "CELL-TRUST".into()),
        ("original_input", terms("trustee")),
        ("swapped_input", terms("alternate-trustee")),
    ]
}

fn parse_stages(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let (k, v) = line.split_once('=').ok_or("invalid skeleton stage field")?;
        if map.insert(k.to_owned(), v.to_owned()).is_some() {
            return Err("duplicate skeleton stage field".into());
        }
    }
    for (key, expected) in comparison_inputs() {
        if map.get(key) != Some(&expected) {
            return Err(format!("stage 7 missing or inconsistent {key}"));
        }
    }
    let inputs = ["cert_digest", "replay_output_digest", "register_state_digest"]
        .map(|k| req_stage(&map, k))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    if Digest32::blake3(inputs.join(":").as_bytes()).to_hex() != req_stage(&map, "stage7_digest")? {
        return Err("stage 7 replay evidence mismatch".into());
    }
    Ok(map)
}

pub(crate) fn checked_stages(dir: &Path) -> Result<BTreeMap<String, String>, String> {
    parse_stages(&fs::read_to_string(dir.join("stages.txt")).map_err(err)?)
}

fn read_stages(root: &Path) -> Result<BTreeMap<String, String>, String> {
    checked_stages(&root.join(DIR))
}

fn req_stage<'a>(stages: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str, String> {
    stages
        .get(key)
        .map(String::as_str)
        .ok_or_else(|| format!("stages.txt missing required key '{key}'"))
}

fn seed_and_run(root: &Path, repo_root: &Path) -> Result<(i32, String, String), String> {
    let lab = crate::m0_reads::lab_binary(repo_root)?;
    let out = Command::new(lab)
        .env_clear()
        .arg("--skeleton-m0-run")
        .arg(root.join(DIR))
        .arg(repo_root.join("registries"))
        .output()
        .map_err(err)?;
    let mut stdout = String::from_utf8(out.stdout).map_err(err)?;
    if out.status.success() {
        let stages = read_stages(root)?;
        let JsonValue::Object(mut summary) = parse_json(stdout.trim()).map_err(err)? else {
            return Err("missing skeleton summary".into());
        };
        for (key, _) in comparison_inputs() {
            summary.insert(key.to_owned(), JsonValue::str(req_stage(&stages, key)?));
        }
        stdout = JsonValue::Object(summary).to_canonical_json();
    }
    Ok((
        out.status.code().unwrap_or(5),
        stdout,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

fn json_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn validate_fdcare_bin(binary: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(binary).map_err(|_| "fdcare binary path is unreadable")?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("refusing to invoke symlink or non-file fdcare binary path".into());
    }
    let canon = binary.canonicalize().map_err(err)?;
    if canon.file_stem().and_then(|s| s.to_str()) != Some("fdcare") {
        return Err("refusing to invoke non-fdcare binary path".into());
    }
    Ok(canon)
}

fn req_u64_stage(stages: &BTreeMap<String, String>, key: &str) -> Result<u64, String> {
    let raw = req_stage(stages, key)?;
    raw.parse::<u64>()
        .map_err(|_| format!("stages.txt key '{key}' is not a u64: '{raw}'"))
}

fn req_bool_stage(stages: &BTreeMap<String, String>, key: &str, expected: bool) -> Result<bool, String> {
    let raw = req_stage(stages, key)?;
    let parsed = match raw {
        "true" => true,
        "false" => false,
        other => return Err(format!("stages.txt key '{key}' is not boolean: '{other}'")),
    };
    if parsed != expected {
        return Err(format!(
            "stages.txt key '{key}' expected {expected}, observed {parsed}"
        ));
    }
    Ok(parsed)
}

fn invoke_fdcare(
    root: &Path,
    binary: &Path,
    argv: &[String],
    bind_env_world: bool,
) -> Result<(i32, String, String), String> {
    let resolved_fdcare = validate_fdcare_bin(binary)?;
    let dir = root.join(DIR);
    let mut cmd = Command::new(&resolved_fdcare);
    cmd.env_clear()
        .current_dir(root)
        .args(argv)
        .arg("--json")
        .env("FDCARE_WORLD_CATALOG", dir.join("catalog.toml"))
        .env("FDCARE_SESSION", dir.join("session.toml"))
        .env("FDCARE_STORE_ROOT", dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", dir.join("keys.toml"))
        .env("FDCARE_TENANT", TENANT)
        .env("FDCARE_TRACE_LOG", root.join(TRACE_LOG))
        .envs([crate::e2e::run::TRACE_KEY])
        .env("SOURCE_DATE_EPOCH", EPOCH);
    if bind_env_world {
        cmd.env("FDCARE_WORLD", WORLD);
    }
    let output = cmd.output().map_err(err)?;
    Ok((
        output.status.code().unwrap_or(5),
        String::from_utf8(output.stdout).map_err(err)?,
        String::from_utf8(output.stderr).map_err(err)?,
    ))
}

/// BLAKE3 over every ledger partition file's relative path and bytes, in sorted path order.
fn partition_digest(root: &Path) -> Result<String, String> {
    let base = root.join(DIR).join("ledger");
    let mut files = Vec::new();
    let mut stack = vec![base.clone()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).map_err(err)? {
            let path = entry.map_err(err)?.path();
            let meta = fs::symlink_metadata(&path).map_err(err)?;
            if meta.file_type().is_symlink() {
                return Err(format!("unexpected symlink in ledger partition: {}", path.display()));
            }
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                files.push(path);
            }
        }
    }
    files.sort();
    let mut preimage = Vec::new();
    for path in files {
        let rel = path.strip_prefix(&base).map_err(err)?;
        let bytes = fs::read(&path).map_err(err)?;
        preimage.extend_from_slice(rel.to_string_lossy().as_bytes());
        preimage.push(0);
        preimage.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        preimage.extend_from_slice(&bytes);
    }
    Ok(Digest32::blake3(&preimage).to_hex())
}

fn stage_report(
    root: &Path,
    stage_num: u8,
    name: &str,
    impl_kind: &str,
    digest_key: &str,
    extra_json: &str,
) -> Result<String, String> {
    let stages = read_stages(root)?;
    let world = req_stage(&stages, "world")?;
    if world != WORLD {
        return Err(format!("stages.txt world mismatch: got '{world}', expected '{WORLD}'"));
    }
    let digest = req_stage(&stages, digest_key)?;
    let _ = Digest32::from_hex(digest).map_err(err)?;
    let law_class = req_stage(&stages, "law_class")?;
    if law_class != "Synthetic" {
        return Err(format!("stages.txt law_class must be Synthetic at M0, got '{law_class}'"));
    }
    let demonstration = req_bool_stage(&stages, "demonstration", true)?;
    let replaces_machinery_gate = req_bool_stage(&stages, "replaces_machinery_gate", false)?;
    let consumer_facing_bytes = req_u64_stage(&stages, "consumer_facing_bytes")?;
    if consumer_facing_bytes != 0 {
        return Err(format!(
            "stages.txt consumer_facing_bytes must be 0, got {consumer_facing_bytes}"
        ));
    }
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"stage-{stage_num}-{name}\",\"provenance\":\"Sim\",\"world\":\"{WORLD}\",\"stage\":{stage_num},\"stage_name\":\"{name}\",\"impl_kind\":\"{impl_kind}\",\"demonstration\":{demonstration},\"replaces_machinery_gate\":{replaces_machinery_gate},\"law_class\":\"{}\",\"consumer_facing_bytes\":{consumer_facing_bytes},\"stage_digest\":\"{digest}\"{extra_json}}}\n",
        json_escape(law_class)
    ))
}

fn receipt_phase(root: &Path) -> Result<String, String> {
    let stages = read_stages(root)?;
    if req_stage(&stages, "world")? != WORLD {
        return Err("stages.txt world mismatch in receipt".into());
    }
    let demonstration = req_bool_stage(&stages, "demonstration", true)?;
    let replaces_machinery_gate = req_bool_stage(&stages, "replaces_machinery_gate", false)?;
    let law_class = req_stage(&stages, "law_class")?;
    if law_class != "Synthetic" {
        return Err(format!("stages.txt law_class expected Synthetic, got '{law_class}'"));
    }
    let consumer_facing_bytes = req_u64_stage(&stages, "consumer_facing_bytes")?;
    let conservation_residual = req_u64_stage(&stages, "conservation_residual")?;
    let custody_harm_margin = req_u64_stage(&stages, "custody_harm_margin")?;
    if consumer_facing_bytes != 0
        || conservation_residual != 0
        || custody_harm_margin != CUSTODY_HARM_MARGIN
    {
        return Err(format!(
            "stages.txt invariant violation: consumer_facing_bytes={consumer_facing_bytes} conservation_residual={conservation_residual} custody_harm_margin={custody_harm_margin}"
        ));
    }
    let cert_digest = req_stage(&stages, "cert_digest")?;
    let replay_output = req_stage(&stages, "replay_output_digest")?;
    let register_state = req_stage(&stages, "register_state_digest")?;
    let stage8_digest = req_stage(&stages, "stage8_digest")?;
    for (k, d) in [
        ("cert_digest", cert_digest),
        ("replay_output_digest", replay_output),
        ("register_state_digest", register_state),
        ("stage8_digest", stage8_digest),
    ] {
        Digest32::from_hex(d).map_err(|e| format!("invalid hex digest for {k}: {e}"))?;
    }
    let mut stage_digests = Vec::with_capacity(7);
    for idx in 1..=7 {
        let key = format!("stage{idx}_digest");
        let val = req_stage(&stages, &key)?;
        Digest32::from_hex(val).map_err(|e| format!("invalid hex digest for {key}: {e}"))?;
        stage_digests.push(val);
    }
    let expected_stage8 = Digest32::blake3(stage_digests.join(":").as_bytes()).to_hex();
    if stage8_digest != expected_stage8 {
        return Err(format!(
            "stage8_digest chain mismatch: recorded={stage8_digest} recomputed={expected_stage8}"
        ));
    }
    let edition_id = req_stage(&stages, "edition_id")?;
    let committed_events = req_u64_stage(&stages, "committed_events")?;
    let replayed_records = req_u64_stage(&stages, "replayed_records")?;

    // Cross-check the real `fdcare replay` envelope saved by stage-7-immutable-replay.
    let replay_raw =
        fs::read_to_string(root.join(DIR).join("replay-envelope.json")).map_err(err)?;
    let replay_json = parse_json(replay_raw.trim()).map_err(err)?;
    let cli_result = replay_json
        .as_object()
        .and_then(|o| o.get("data"))
        .and_then(JsonValue::as_object)
        .and_then(|d| d.get("result"))
        .and_then(JsonValue::as_str);
    let cli_output = replay_json
        .as_object()
        .and_then(|o| o.get("data"))
        .and_then(JsonValue::as_object)
        .and_then(|d| d.get("output"))
        .and_then(JsonValue::as_str);
    if cli_result != Some("match") || cli_output != Some(replay_output) {
        return Err(format!(
            "CLI replay output mismatch: result={cli_result:?} output={cli_output:?} expected={replay_output}"
        ));
    }

    Ok(format!(
        "{{\"ok\":true,\"phase\":\"stage-8-receipt\",\"provenance\":\"Sim\",\"world\":\"{WORLD}\",\"stage\":8,\"stage_name\":\"receipt\",\"impl_kind\":\"real\",\"demonstration\":{demonstration},\"replaces_machinery_gate\":{replaces_machinery_gate},\"law_class\":\"{}\",\"edition_id\":\"{}\",\"consumer_facing_bytes\":{consumer_facing_bytes},\"stages_total\":8,\"stub_stages\":5,\"real_stages\":3,\"committed_events\":\"{committed_events}\",\"replayed_records\":\"{replayed_records}\",\"custody_harm_margin\":{custody_harm_margin},\"conservation_residual\":{conservation_residual},\"replay_verified_by_cli\":true,\"cert_digest\":\"{cert_digest}\",\"replay_output_digest\":\"{replay_output}\",\"register_state_digest\":\"{register_state}\",\"receipt_digest\":\"{stage8_digest}\"}}\n",
        json_escape(law_class),
        json_escape(edition_id)
    ))
}

/// Negative control 1 (kernel): an agent `Assertion` claim — even with matching signature/label —
/// can NEVER move register state (`FDCARE-REF-205`, exit `3`; `NL-18`, `G-ASSERT`).
fn neg_agent_reserved_act() -> Result<(i32, String, String), String> {
    let t0 = DcInstant::from_secs(1_796_083_200).map_err(err)?;
    let t1 = DcInstant::from_secs(1_796_169_600).map_err(err)?;
    let mut tenants = BTreeSet::new();
    tenants.insert(TenantId::mint(TENANT).map_err(err)?);
    let conf = ClaimConfidentiality::new(
        SourceRights::public_core(
            Digest32::blake3(b"skel-m0-lin"),
            Digest32::blake3(b"skel-m0-terms"),
        ),
        tenants,
        SensitivityTier::Tenant,
        BTreeSet::new(),
    );
    let stamp = TemporalStamp {
        valid: Interval::point(t0),
        collected: Some(t0),
        available: t0,
        recorded: RecordRef::new("CELL-CUST", 1, t0, None).map_err(err)?,
        vintage: Some(VintageRef::mint("vintage-skel-m0").map_err(err)?),
    };
    let assertion = Claim::derive_leaf(LeafClaimInput {
        world: WorldRef::new(
            WorldKind::Sim,
            WorldInstance::mint("W-skel-m0").map_err(err)?,
        ),
        subject: SubjectId::Case(CaseId::mint(1001)),
        measurand: MeasurandId::mint("disposition-release-claim").map_err(err)?,
        family: MeasurandFamily::World,
        qty: QtySpec::new("status", "unit", "agent_assertion", "v2026-12"),
        support: Support::new(
            SupportUnit::Case(CaseId::mint(1001)),
            TemporalSupport::Instant,
            None,
        ),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr: Representation::Interval {
            lo: Bound::Finite(1.0),
            hi: Bound::Finite(1.0),
            kind: IntervalKind::Enclosure,
        },
        epistemic: EpistemicStatus::KnownKnown,
        source_kind: LeafEvidenceSource::UnverifiedAssertion(AssertionSource::Agent),
        absence: None,
        uu: None,
        validity: Validity::new(t0, t1, AoaStatus::Inside, "sim-skel-m0"),
        provenance: ProvenanceNode::leaf("agent.assertion.v0", vec![], vec![]),
        confidentiality: conf,
        producer: Producer::Agent {
            program: "fdcare-agent".to_owned(),
            model: "sim-policy".to_owned(),
            version: "0.1.0".to_owned(),
            session: SessionId::mint("skel-m0-neg").map_err(err)?,
        },
        forecast: None,
        time: stamp,
        determinism: DeterminismClass::Exact,
        supersedes: None,
    })
    .map_err(err)?;

    let Err(refusal) = guard_register_state_transition(RegisterUpdateEvidence::Claim {
        claim: &assertion,
        matching_signature_or_label: Some("sig:ed25519:matching-director-label"),
    }) else {
        return Err("agent Assertion unexpectedly moved register state".into());
    };
    if refusal.refusal_code() != ClaimRefusalCode::AssertionCannotChangeState {
        return Err(format!("expected 205 AssertionCannotChangeState, got {refusal}"));
    }
    let code = refusal.code();
    let exit = i32::from(refusal.exit_code());
    let fix = json_escape(refusal.fix());
    Ok((
        exit,
        format!(
            "{{\"ok\":false,\"phase\":\"neg-agent-reserved-act\",\"provenance\":\"Sim\",\"refusal_code\":\"FDCARE-REF-{code:03}\",\"refusal_fix\":\"{fix}\",\"state_changed\":false}}\n"
        ),
        String::new(),
    ))
}

/// Negative control 2 (kernel): unilateral Give leg without Receive refuses release with
/// `FDCARE-REF-126` (`UnilateralCustodyLeg`, exit `3`), keeps giver accountable & bay occupied,
/// and escalates past `countersign_by` to `CustodyUnknown` (`FDCARE-REF-127`).
fn neg_one_leg_custody() -> Result<(i32, String, String), String> {
    let t0 = DcInstant::from_secs(1_796_083_200).map_err(err)?;
    let t_give = DcInstant::from_secs(1_796_086_800).map_err(err)?;
    let t_deadline = DcInstant::from_secs(1_796_090_400).map_err(err)?;
    let t_expired = DcInstant::from_secs(1_796_090_401).map_err(err)?;

    let site = SiteId::mint(10);
    let unit = RemainsUnitId::mint(1099);
    let decedent = TenantDecedentKey::derive_from_salt_and_nonce(&[0x22; 32], &[0x99; 32]);
    let case_id = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(1099));
    let tag = TagDigest::from_digest(Digest32::blake3(b"skel-m0-neg-one-leg-tag"));
    let giver = RoleId::mint("removal-tech").map_err(err)?;
    let receiver = RoleId::mint("director").map_err(err)?;
    let loc = CustodyLocation {
        site,
        bay: ResourceId::mint(1),
        refrigerated: false,
    };

    let mut ledger = BilateralCustodyLedger::new();
    ledger
        .intake_unit(
            unit,
            decedent,
            case_id,
            RemainsForm::Body,
            tag,
            giver.clone(),
            loc,
            t0,
            &mut NoopCustodyTraceSink,
        )
        .map_err(err)?;
    let give = GiveLegEvidence::new_signed(
        unit,
        OccurrenceId::mint(2269),
        giver.clone(),
        receiver.clone(),
        tag,
        loc,
        t_give,
        t_deadline,
    );
    ledger
        .record_give_leg(give, &mut NoopCustodyTraceSink)
        .map_err(err)?;

    let holder_still_giver = ledger
        .units
        .get(&unit)
        .and_then(|u| u.accountable_holder())
        == Some(&giver);
    let bay_still_occupied = ledger.site_occupancy(site) == 1;
    let release_during_transfer = ledger.release_unit(
        unit,
        tag,
        receiver.clone(),
        Digest32::blake3(b"blocked-release"),
        t_deadline,
        &mut NoopCustodyTraceSink,
    );
    let refused_126 = matches!(
        release_during_transfer,
        Err(CustodyRefusal::UnilateralCustodyLeg { .. })
    );

    let escalated = ledger
        .sweep_expired_open_legs(t_expired, &mut NoopCustodyTraceSink)
        .map_err(err)?;
    let escalated_to_unknown = escalated == vec![unit]
        && matches!(
            ledger.units.get(&unit).map(|u| &u.state),
            Some(BilateralCustodyState::CustodyUnknown { .. })
        );
    let release_after_expiry = ledger.release_unit(
        unit,
        tag,
        receiver,
        Digest32::blake3(b"blocked-release-expired"),
        t_expired,
        &mut NoopCustodyTraceSink,
    );
    let refused_127 = matches!(
        release_after_expiry,
        Err(CustodyRefusal::DecedentCustodyUnknown { .. })
    );
    let conservation = ledger
        .audit_conservation(site, None, &mut NoopCustodyTraceSink)
        .map_err(|f| f.to_string())?;

    if !(holder_still_giver
        && bay_still_occupied
        && refused_126
        && escalated_to_unknown
        && refused_127
        && conservation.residual == 0)
    {
        return Err(format!(
            "one-leg custody negative failed: holder_still_giver={holder_still_giver} bay_still_occupied={bay_still_occupied} refused_126={refused_126} escalated_to_unknown={escalated_to_unknown} refused_127={refused_127} residual={}",
            conservation.residual
        ));
    }

    Ok((
        3,
        "{\"ok\":false,\"phase\":\"neg-one-leg-custody\",\"provenance\":\"Sim\",\"refusal_code\":\"FDCARE-REF-126\",\"refusal_fix\":\"complete Receive leg before release or transfer; open legs escalate to FDCARE-REF-127 CustodyUnknown past countersign_by\",\"holder_still_giver\":true,\"bay_still_occupied\":true,\"escalated_to_unknown_127\":true,\"conservation_residual\":0}\n"
            .to_owned(),
        String::new(),
    ))
}

fn audit(root: &Path) -> Result<String, String> {
    let before = fs::read_to_string(root.join(DIR).join("partition-baseline.txt")).map_err(err)?;
    let partition_unchanged = before == partition_digest(root)?;
    if !partition_unchanged {
        return Err("walking skeleton CLI reads mutated partition bytes".into());
    }
    let trace = fs::read_to_string(root.join(TRACE_LOG)).map_err(err)?;
    let replay_matched = trace.contains("\"event\":\"certified_replay_match\"");
    let tenant_absent = !trace.contains(TENANT);
    if !(replay_matched && tenant_absent) {
        return Err(format!(
            "skeleton-m0 trace check failed: replay_matched={replay_matched} tenant_absent={tenant_absent}"
        ));
    }
    Ok(
        "{\"ok\":true,\"phase\":\"audit\",\"provenance\":\"Sim\",\"partition_unchanged\":true,\"replay_match_traced\":true,\"tenant_absent\":true,\"demonstration\":true,\"replaces_machinery_gate\":false}\n"
            .to_owned(),
    )
}

/// Execute a fixture phase against an explicit e2e sandbox without touching process globals.
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    let root = match world_dir.canonicalize() {
        Ok(root) => root,
        Err(e) => {
            return (
                5,
                String::new(),
                format!("skeleton-m0 fixture: sandbox: {e}\n"),
            );
        }
    };
    let ok = |out: String| (0, out, String::new());
    let result = match phase.as_str() {
        "seed-and-run" => seed_and_run(&root, repo_root),
        "stage-1-first-call" => stage_report(&root, 1, "first-call", "stub", "stage1_digest", "").map(ok),
        "stage-2-reservation" => read_stages(&root)
            .and_then(|s| {
                let bps = req_u64_stage(&s, "blocking_bps")?;
                stage_report(
                    &root,
                    2,
                    "reservation",
                    "stub",
                    "stage2_digest",
                    &format!(",\"rated_bays\":4,\"blocking_bps\":\"{bps}\""),
                )
            })
            .map(ok),
        "stage-3-modeled-human-act" => read_stages(&root)
            .and_then(|s| {
                let count = req_u64_stage(&s, "reserved_acts_validated")?;
                stage_report(
                    &root,
                    3,
                    "modeled-human-act",
                    "stub",
                    "stage3_digest",
                    &format!(
                        ",\"human_act_source\":\"sealer_standin\",\"agent_path\":false,\"reserved_acts_validated\":\"{count}\""
                    ),
                )
            })
            .map(ok),
        "stage-4-custody-movement" => read_stages(&root)
            .and_then(|s| {
                let residual = req_u64_stage(&s, "conservation_residual")?;
                let margin = req_u64_stage(&s, "custody_harm_margin")?;
                if residual != 0 || margin != CUSTODY_HARM_MARGIN {
                    return Err(format!(
                        "stage 4 conservation/margin violation: residual={residual} margin={margin}"
                    ));
                }
                stage_report(
                    &root,
                    4,
                    "custody-movement",
                    "real",
                    "stage4_digest",
                    &format!(
                        ",\"two_leg_verified\":true,\"conservation_residual\":{residual},\"custody_harm_margin\":{margin}"
                    ),
                )
            })
            .map(ok),
        "stage-5-service-completion" => read_stages(&root)
            .and_then(|s| {
                let residual = req_u64_stage(&s, "conservation_residual")?;
                if residual != 0 {
                    return Err(format!("stage 5 non-zero conservation residual: {residual}"));
                }
                stage_report(
                    &root,
                    5,
                    "service-completion",
                    "stub",
                    "stage5_digest",
                    &format!(
                        ",\"stage2_identity_verified\":true,\"released_to_disposition\":true,\"conservation_residual\":{residual}"
                    ),
                )
            })
            .map(ok),
        "stage-6-cash-and-obligation" => read_stages(&root)
            .and_then(|s| {
                let dep = req_u64_stage(&s, "tx_deposited_minor")?;
                let refund = req_u64_stage(&s, "tx_refund_minor")?;
                let ed = json_escape(req_stage(&s, "edition_id")?);
                stage_report(
                    &root,
                    6,
                    "cash-and-obligation",
                    "stub",
                    "stage6_digest",
                    &format!(
                        ",\"edition_id\":\"{ed}\",\"tx_deposited_minor\":\"{dep}\",\"tx_refund_minor\":\"{refund}\""
                    ),
                )
            })
            .map(ok),
        "stage-8-receipt" => receipt_phase(&root).map(ok),
        "neg-agent-reserved-act" => neg_agent_reserved_act(),
        "neg-one-leg-custody" => neg_one_leg_custody(),
        "audit" => audit(&root).map(ok),
        _ => run_cli_phase(&root, phase, fdcare_bin),
    };
    result.unwrap_or_else(|e| (5, String::new(), format!("skeleton-m0 fixture failed: {e}\n")))
}

fn run_cli_phase(
    root: &Path,
    phase: &str,
    fdcare_bin: Option<&Path>,
) -> Result<(i32, String, String), String> {
    let binary = fdcare_bin.ok_or("the real fdcare binary is required (FDCARE_BIN)")?;
    let (argv, bind_env): (Vec<String>, bool) = match phase {
        "world-open" => (
            vec!["world".into(), "open".into(), WORLD.into()],
            false,
        ),
        "head-baseline" | "head-after" => (vec!["ledger".into(), "head".into()], true),
        "ops-snapshot" => (vec!["ops".into(), "snapshot".into()], true),
        "case-show" => (vec!["case".into(), "show".into(), "C-1-1001".into()], true),
        "stage-7-immutable-replay" => {
            let stages = read_stages(root)?;
            let cert = req_stage(&stages, "cert_digest")?.to_owned();
            (vec!["replay".into(), cert], true)
        }
        "rules-show-synthetic" => (
            vec![
                "rules".into(),
                "show".into(),
                "--jur".into(),
                "US-TX".into(),
                "--topic".into(),
                "preneed-deposit".into(),
                "--date".into(),
                "2026-12-01".into(),
            ],
            true,
        ),
        "neg-cli-reserved-act-524" => (
            vec![
                "act".into(),
                "attest".into(),
                "DispositionReleased".into(),
            ],
            true,
        ),
        "neg-next-zero-reserved" => (
            vec!["next".into(), "--count".into(), "50".into()],
            true,
        ),
        _ => return Err(format!("unknown phase '{phase}'\n{USAGE}")),
    };

    let (exit, stdout, stderr) = invoke_fdcare(root, binary, &argv, bind_env)?;
    let dir = root.join(DIR);
    match phase {
        "head-baseline" => {
            fs::write(dir.join("head-baseline.json"), &stdout).map_err(err)?;
            fs::write(dir.join("partition-baseline.txt"), partition_digest(root)?).map_err(err)?;
        }
        "stage-7-immutable-replay" => {
            fs::write(dir.join("replay-envelope.json"), &stdout).map_err(err)?;
        }
        "head-after" => {
            let before = fs::read_to_string(dir.join("head-baseline.json")).map_err(err)?;
            if before != stdout {
                return Err("ledger head changed across walking skeleton reads".into());
            }
        }
        _ => {}
    }
    Ok((exit, stdout, stderr))
}

/// CLI entrypoint for `xtask skeleton-m0-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/skeleton-m0-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (
            5,
            String::new(),
            format!("skeleton-m0 fixture: sandbox: {e}\n"),
        );
    }
    let fdcare = std::env::var_os("FDCARE_BIN")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    execute_in_sandbox(args, &world_dir, repo_root, fdcare.as_deref())
}

/// Registered `e2e:skeleton-m0` script (`BD-226`, plan §39.1, §35.6, `WP-38`).
#[must_use]
pub fn e2e_script() -> Script {
    let step = |name: &str, phase: &str, expect: Expect| {
        Step::new(
            name,
            vec!["xtask".into(), "skeleton-m0-fixture".into(), phase.into()],
            expect,
        )
    };
    let expect = |exit: i32, paths: &[(&str, JsonValue)]| -> Expect {
        paths
            .iter()
            .try_fold(Expect::ok().with_exit(exit), |e, (ptr, v)| {
                e.with_json_path(ptr, v.clone())
            })
            .expect("skeleton-m0 expectation")
    };
    let s = JsonValue::str;
    let t = JsonValue::Bool(true);
    let f = JsonValue::Bool(false);
    let compare = |mut checks: Expect| {
        for (key, value) in comparison_inputs() {
            checks = checks
                .with_json_path(&format!("/{key}"), JsonValue::str(value))
                .expect("stage 7 comparison identity");
        }
        checks.with_evidence(PathPat::Exact("skeleton-m0/stages.txt".to_owned()))
    };

    Script {
        name: "skeleton-m0".to_owned(),
        description: "BD-226 Walking Skeleton v0 on stubs in a sealed Sim world under Synthetic law: first call -> reservation -> modeled human act (sealer stand-in, never agent) -> two-leg custody movement (zero-margin KA-DC-8) -> service completion -> cash & obligation (Synthetic TX preneed) -> immutable CLI certified replay -> demonstration receipt, plus agent reserved-act (205/524) and one-leg custody (126/127) negatives and read-only partition invariance".to_owned(),
        world_id: "sim-skeleton-m0-001".to_owned(),
        seed: 226,
        steps: vec![
            step(
                "seed-and-run",
                "seed-and-run",
                compare(expect(
                    0,
                    &[
                        ("/ok", t.clone()),
                        ("/provenance", s("Sim")),
                        ("/world", s(WORLD)),
                        ("/demonstration", t.clone()),
                        ("/replaces_machinery_gate", f.clone()),
                        ("/law_class", s("Synthetic")),
                        ("/consumer_facing_bytes", JsonValue::Int(0)),
                        ("/stages", JsonValue::Int(8)),
                        ("/stub_stages", JsonValue::Int(5)),
                        ("/real_stages", JsonValue::Int(3)),
                        ("/conservation_residual", JsonValue::Int(0)),
                        ("/custody_harm_margin", JsonValue::Int(0)),
                    ],
                )),
            ),
            step(
                "world-open",
                "world-open",
                expect(
                    0,
                    &[
                        ("/verb", s("world open")),
                        ("/world/kind", s("sim")),
                        ("/world/instance", s("W-skel-m0")),
                    ],
                ),
            ),
            step(
                "head-baseline",
                "head-baseline",
                expect(0, &[("/verb", s("ledger head"))]),
            ),
            step(
                "stage-1-first-call",
                "stage-1-first-call",
                expect(
                    0,
                    &[
                        ("/stage", JsonValue::Int(1)),
                        ("/impl_kind", s("stub")),
                        ("/demonstration", t.clone()),
                        ("/law_class", s("Synthetic")),
                        ("/consumer_facing_bytes", JsonValue::Int(0)),
                    ],
                ),
            ),
            step(
                "stage-2-reservation",
                "stage-2-reservation",
                expect(
                    0,
                    &[
                        ("/stage", JsonValue::Int(2)),
                        ("/impl_kind", s("stub")),
                        ("/rated_bays", JsonValue::Int(4)),
                        ("/demonstration", t.clone()),
                    ],
                ),
            ),
            step(
                "stage-3-modeled-human-act",
                "stage-3-modeled-human-act",
                expect(
                    0,
                    &[
                        ("/stage", JsonValue::Int(3)),
                        ("/impl_kind", s("stub")),
                        ("/human_act_source", s("sealer_standin")),
                        ("/agent_path", f.clone()),
                        ("/reserved_acts_validated", s("41")),
                    ],
                ),
            ),
            step(
                "stage-4-custody-movement",
                "stage-4-custody-movement",
                expect(
                    0,
                    &[
                        ("/stage", JsonValue::Int(4)),
                        ("/impl_kind", s("real")),
                        ("/two_leg_verified", t.clone()),
                        ("/conservation_residual", JsonValue::Int(0)),
                        ("/custody_harm_margin", JsonValue::Int(0)),
                    ],
                ),
            ),
            step(
                "stage-5-service-completion",
                "stage-5-service-completion",
                expect(
                    0,
                    &[
                        ("/stage", JsonValue::Int(5)),
                        ("/impl_kind", s("stub")),
                        ("/stage2_identity_verified", t.clone()),
                        ("/released_to_disposition", t.clone()),
                        ("/conservation_residual", JsonValue::Int(0)),
                    ],
                ),
            ),
            step(
                "stage-6-cash-and-obligation",
                "stage-6-cash-and-obligation",
                expect(
                    0,
                    &[
                        ("/stage", JsonValue::Int(6)),
                        ("/impl_kind", s("stub")),
                        ("/edition_id", s("US-TX-PRENEED-2026-SYNTH")),
                        ("/tx_deposited_minor", s("900000")),
                        ("/tx_refund_minor", s("930000")),
                        ("/law_class", s("Synthetic")),
                    ],
                ),
            ),
            step(
                "cli-ops-snapshot",
                "ops-snapshot",
                expect(
                    0,
                    &[
                        ("/verb", s("ops snapshot")),
                        ("/data/snapshot/counts/cases", s("1")),
                        ("/data/snapshot/sites/0/site", s("S-10")),
                        ("/flags/execution_authorized", f.clone()),
                    ],
                ),
            ),
            step(
                "cli-case-show",
                "case-show",
                expect(
                    0,
                    &[
                        ("/verb", s("case show")),
                        ("/data/case/case", s("C-1-1001")),
                        ("/data/case/status", s("Closed")),
                        ("/data/custody/units/0/state", s("Released")),
                    ],
                ),
            ),
            step(
                "stage-7-immutable-replay",
                "stage-7-immutable-replay",
                expect(
                    0,
                    &[
                        ("/verb", s("replay")),
                        ("/data/result", s("match")),
                        ("/data/class", s("Exact")),
                        ("/data/anchor_is_current", t.clone()),
                    ],
                ),
            ),
            step(
                "rules-show-synthetic",
                "rules-show-synthetic",
                expect(
                    0,
                    &[
                        ("/verb", s("rules show")),
                        ("/data/rules/edition", s("US-TX-PRENEED-2026-SYNTH")),
                        ("/data/rules/verification", s("Synthetic")),
                        ("/flags/execution_authorized", f.clone()),
                    ],
                ),
            ),
            step(
                "stage-8-receipt",
                "stage-8-receipt",
                expect(
                    0,
                    &[
                        ("/stage", JsonValue::Int(8)),
                        ("/impl_kind", s("real")),
                        ("/demonstration", t.clone()),
                        ("/replaces_machinery_gate", f.clone()),
                        ("/law_class", s("Synthetic")),
                        ("/consumer_facing_bytes", JsonValue::Int(0)),
                        ("/stages_total", JsonValue::Int(8)),
                        ("/stub_stages", JsonValue::Int(5)),
                        ("/real_stages", JsonValue::Int(3)),
                        ("/replay_verified_by_cli", t.clone()),
                        ("/conservation_residual", JsonValue::Int(0)),
                    ],
                ),
            ),
            step(
                "neg-agent-reserved-act-205",
                "neg-agent-reserved-act",
                expect(
                    3,
                    &[
                        ("/ok", f.clone()),
                        ("/refusal_code", s("FDCARE-REF-205")),
                        ("/state_changed", f.clone()),
                    ],
                )
                .with_refusal(RefusalCode::from_u16(205)),
            ),
            step(
                "neg-cli-reserved-act-524",
                "neg-cli-reserved-act-524",
                expect(
                    8,
                    &[
                        ("/status", s("refused")),
                        ("/refusal/code", s("FDCARE-REF-524")),
                    ],
                )
                .with_refusal(RefusalCode::from_u16(524)),
            ),
            step(
                "neg-next-zero-reserved",
                "neg-next-zero-reserved",
                expect(
                    4,
                    &[
                        ("/verb", s("next")),
                        ("/data/next/reserved_acts_proposed", s("0")),
                    ],
                ),
            ),
            step(
                "neg-one-leg-custody-126",
                "neg-one-leg-custody",
                expect(
                    3,
                    &[
                        ("/ok", f),
                        ("/refusal_code", s("FDCARE-REF-126")),
                        ("/holder_still_giver", t.clone()),
                        ("/bay_still_occupied", t.clone()),
                        ("/escalated_to_unknown_127", t.clone()),
                        ("/conservation_residual", JsonValue::Int(0)),
                    ],
                )
                .with_refusal(RefusalCode::from_u16(126)),
            ),
            step(
                "head-unchanged",
                "head-after",
                expect(0, &[("/verb", s("ledger head"))]),
            ),
            step(
                "audit-readonly-and-trace",
                "audit",
                expect(
                    0,
                    &[
                        ("/partition_unchanged", t.clone()),
                        ("/replay_match_traced", t.clone()),
                        ("/tenant_absent", t.clone()),
                        ("/demonstration", t),
                    ],
                )
                .with_evidence(PathPat::Exact(TRACE_LOG.to_owned())),
            ),
            Step::new(
                "check-envelopes",
                vec!["xtask".to_owned(), "check-envelopes".to_owned()],
                Expect::ok(),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::e2e::{validate_argv, validate_world_id};

    #[test]
    fn a_partial_or_substituted_comparison_cannot_support_a_receipt() {
        let cert = Digest32::blake3(b"cert").to_hex();
        let replay = Digest32::blake3(b"replay").to_hex();
        let summary = Digest32::blake3(b"summary").to_hex();
        let stage = Digest32::blake3(format!("{cert}:{replay}:{summary}").as_bytes()).to_hex();
        let partial = format!("cert_digest={cert}\nreplay_output_digest={replay}\nregister_state_digest={summary}\nstage7_digest={stage}\n");
        assert!(parse_stages(&partial).is_err());
        let mut all = partial;
        for (k, v) in comparison_inputs() {
            all.push_str(&format!("{k}={v}\n"));
        }
        let original = parse_stages(&all).unwrap();
        for changed in [
            all.replace("comparison=full", "comparison=v1"),
            all.replace("CELL-TRUST", "CELL-CASE"),
            all.replace(&original["swapped_input"], &original["original_input"]),
            all.replace(&original["comparison_revision"], &cert),
            all.replace(&summary, &cert),
            format!("{all}comparison=full\n"),
        ] {
            assert!(parse_stages(&changed).is_err());
        }
    }

    #[test]
    fn skeleton_m0_script_and_negatives_are_well_formed() {
        let script = e2e_script();
        assert_eq!(script.name, "skeleton-m0");
        validate_world_id(&script.world_id).unwrap();
        for step in &script.steps {
            validate_argv(&step.argv).unwrap();
        }
        let (code_205, out_205, _) = neg_agent_reserved_act().unwrap();
        assert_eq!(code_205, 3);
        assert!(out_205.contains("FDCARE-REF-205"), "{out_205}");
        let (code_126, out_126, _) = neg_one_leg_custody().unwrap();
        assert_eq!(code_126, 3);
        assert!(out_126.contains("FDCARE-REF-126"), "{out_126}");
        assert!(out_126.contains("\"escalated_to_unknown_127\":true"), "{out_126}");
    }
}
