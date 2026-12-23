//! BD-058: `claim show|why|trace|absence`, `units show` and `time show` through the built binary.
//!
//! The partition is a provisioned Sim world holding the real §10.4 week-1 tape and the claims
//! `fdcare_ledger::claims::seed_week_1_claims` derives from it with source metadata from
//! `registries/sources.toml`: snapshot-age leaves, their oldest-age derived claim, an A2
//! none-found claim, and a forged copy of that claim with its colour byte raised. Every read
//! re-derives the stored body through the `FMT-CLAIM-1` decoder. Envelopes are frozen as goldens,
//! and the ledger head and every partition byte are identical before and after the reads.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_claim::{
    Claim, ClaimRefusalCode, LeafClaimInput, LeafEvidenceSource, RefClassId, UuTerm,
};
use fdcare_cli::envelope::{Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::{Digest32, TenantId, WorldKind};
use fdcare_core::registry::{Milestone, load_sources, parse_toml};
use fdcare_core::time::DcInstant;
use fdcare_ledger::claims::{
    ClaimLedgerView, SeededRole, WeekOneClaims, commit_claim, seed_week_1_claims,
};
use fdcare_ledger::ledger::{CellId, CellMacKey, LedgerWriter, NoopTraceSink};
use fdcare_ledger::tape::{TapeRegistry, populate_section_10_4_week_1_tape};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const CLAIM_SHOW_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/claim_show.golden.json");
const CLAIM_WHY_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/claim_why.golden.json");
const CLAIM_TRACE_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/claim_trace.golden.json");
const CLAIM_ABSENCE_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/claim_absence.golden.json");
const UNITS_SHOW_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/units_show.golden.json");
const TIME_SHOW_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/time_show.golden.json");
const TENANT: &str = "operator-claims";
/// The CLI clock: one day after the tape cut, inside every A2 decay horizon.
const EPOCH: &str = "8640000";
const CUT_SECS: i64 = 8_600_000;

struct World {
    dir: PathBuf,
    claims: WeekOneClaims,
}

impl World {
    fn id(&self, role: SeededRole, lane: Option<&str>) -> String {
        self.claims
            .claims
            .iter()
            .find(|c| c.role == role && (lane.is_none() || c.lane.as_deref() == lane))
            .map(|c| c.id.as_digest().to_hex())
            .unwrap_or_else(|| panic!("no {role:?} claim"))
    }
}

fn sandbox() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!(
            "claim-reads-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// Provision `sim:W-claims`: the real week-1 tape, an empty case cell, and the claims the ledger
/// seed derives from that tape.
fn provision() -> World {
    provision_with_store().0
}

fn provision_with_store() -> (World, FilesystemStore) {
    let dir = sandbox();
    let selector = WorldSelector::parse("sim:W-claims").unwrap();
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"bundle")).unwrap(),
    ])
    .unwrap();
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).unwrap();
    fs::write(
        dir.join("keys.toml"),
        format!(
            "tape = \"{}\"\ncase = \"{}\"\nclaim = \"{}\"\n",
            "57".repeat(32),
            "58".repeat(32),
            "59".repeat(32)
        ),
    )
    .unwrap();
    let keys = BTreeMap::from([
        (CellId::Tape, CellMacKey::from_bytes([0x57; 32])),
        (CellId::Case, CellMacKey::from_bytes([0x58; 32])),
        (CellId::Claim, CellMacKey::from_bytes([0x59; 32])),
    ]);
    let mut store = FilesystemStore::create(
        &dir.join("ledger"),
        StoreIdentity::new(selector.world().clone(), TenantId::mint(TENANT).unwrap()),
        keys,
    )
    .unwrap();
    let mut writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut NoopTraceSink)
            .unwrap();
    let committed = populate_section_10_4_week_1_tape(
        &mut TapeRegistry::new(WorldKind::Sim),
        &mut store,
        &mut writer,
        DcInstant::from_secs(CUT_SECS).unwrap(),
        DcInstant::EPOCH,
        &mut NoopTraceSink,
    )
    .unwrap();
    writer.close(&mut store).unwrap();
    let sources = load_sources(
        &parse_toml(include_str!("../../../registries/sources.toml")).unwrap(),
        Milestone::M0,
    )
    .unwrap();
    let claims = seed_week_1_claims(
        &mut store,
        selector.world(),
        &committed,
        &sources,
        &mut NoopTraceSink,
    )
    .unwrap();
    (World { dir, claims }, store)
}

fn command(world: &World, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fdcare"));
    cmd.env_clear()
        .args(args)
        .env("FDCARE_WORLD", "sim:W-claims")
        .env("FDCARE_WORLD_CATALOG", world.dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", world.dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", world.dir.join("keys.toml"))
        .env("FDCARE_TENANT", TENANT)
        .env("FDCARE_TRACE_LOG", world.dir.join("claim-reads.jsonl"))
        .env("SOURCE_DATE_EPOCH", EPOCH);
    cmd
}

/// Run the binary with an explicit environment and verify the sealed envelope it prints.
fn call(world: &World, args: &[&str], exit: i32) -> (Vec<u8>, Envelope) {
    let out = command(world, args).arg("--json").output().unwrap();
    let stdout = std::str::from_utf8(&out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(exit),
        "{args:?}: {stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let envelope = Envelope::decode_and_verify(
        stdout.trim(),
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("{args:?}: {e}\n{stdout}"));
    (out.stdout, envelope)
}

fn text<'a>(o: &'a JsonObject, key: &str) -> &'a str {
    o.get(key)
        .and_then(JsonValue::as_str)
        .unwrap_or_else(|| panic!("{key} is not a string"))
}

fn obj<'a>(o: &'a JsonObject, key: &str) -> &'a JsonObject {
    o.get(key)
        .and_then(JsonValue::as_object)
        .unwrap_or_else(|| panic!("{key} is not an object"))
}

fn arr<'a>(o: &'a JsonObject, key: &str) -> &'a [JsonValue] {
    o.get(key)
        .and_then(JsonValue::as_array)
        .unwrap_or_else(|| panic!("{key} is not an array"))
}

fn refusal(envelope: &Envelope, code: u16) -> (String, Vec<String>) {
    let refusal = envelope.refusal().expect("refusal");
    assert_eq!(refusal.code.as_u16(), code, "{}", refusal.what);
    let fix = refusal.fix_cmd.clone().expect("concrete fix command");
    (fix.verb, fix.argv)
}

/// Every partition file and its bytes, so a read that wrote anything is caught.
fn partition_bytes(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    out
}

/// Write every produced envelope under `target/test-logs/claim-reads-goldens/` so a changed
/// golden can be reviewed, then compare each with its frozen bytes.
fn assert_goldens(produced: &[(&str, &[u8], &[u8])]) {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-logs/claim-reads-goldens");
    fs::create_dir_all(&dir).unwrap();
    for (name, actual, _) in produced {
        fs::write(dir.join(name), actual).unwrap();
    }
    for (name, actual, expected) in produced {
        assert!(
            actual == expected,
            "{name} differs from the frozen golden; produced bytes are in {}",
            dir.join(name).display()
        );
    }
}

#[test]
fn cards_and_explanations_distinguish_inspection_from_uu_admission() {
    let (world, mut store) = provision_with_store();
    let cells = [CellId::Tape, CellId::Case, CellId::Claim];
    let open = |store: &mut FilesystemStore| {
        ClaimLedgerView::open(store, WorldKind::Sim, &cells, &mut NoopTraceSink).unwrap()
    };
    let view = open(&mut store);
    let id = world.claims.first(SeededRole::Leaf).unwrap().id;
    let leaf = view.read(&store, id).unwrap();
    let record = view.record(id).unwrap();
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Claim,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let mut cases = vec![(id, "no term", None)];
    for (name, term) in [
        (
            "FlipMargin",
            UuTerm::FlipMargin {
                margin_description: "another capture changes the age".into(),
            },
        ),
        (
            "ReferenceClass",
            UuTerm::ReferenceClass {
                refclass: RefClassId::parse("REFCLASS-HISTORICAL").unwrap(),
                epsilon_bps: 400,
            },
        ),
        (
            "CatchAll",
            UuTerm::CatchAll {
                h0_bps: 110,
                floor_bps: 100,
            },
        ),
        (
            "NotDecisionRelevant",
            UuTerm::NotDecisionRelevant {
                justification: "archived evidence".into(),
            },
        ),
    ] {
        // Hold the actual week-one tape record and its dependencies fixed.
        let claim = Claim::derive_leaf(LeafClaimInput {
            world: leaf.world().clone(),
            subject: leaf.subject(),
            measurand: leaf.measurand().clone(),
            family: leaf.family().clone(),
            qty: leaf.qty().clone(),
            support: leaf.support().clone(),
            additivity: leaf.additivity().clone(),
            repr: leaf.repr().clone(),
            epistemic: *leaf.epistemic(),
            source_kind: LeafEvidenceSource::AuthenticatedRegisterLog,
            absence: None,
            uu: Some(term.clone()),
            validity: leaf.validity().clone(),
            provenance: leaf.provenance().clone(),
            confidentiality: leaf.confidentiality().clone(),
            producer: leaf.producer().clone(),
            forecast: None,
            time: leaf.time().clone(),
            determinism: leaf.determinism(),
            supersedes: None,
        })
        .unwrap();
        commit_claim(
            &mut store,
            &mut writer,
            &claim,
            record.deps.clone(),
            record.recorded.clone(),
            &mut NoopTraceSink,
        )
        .unwrap();
        cases.push((claim.id(), name, Some(term)));
    }
    writer.close(&mut store).unwrap();
    let view = open(&mut store);
    for (id, _, expected) in &cases {
        assert_eq!(view.read(&store, *id).unwrap().uu(), expected.as_ref());
    }
    drop(store);
    let before = partition_bytes(&world.dir.join("ledger"));
    for (id, name, term) in cases {
        let id = id.as_digest().to_hex();
        let admitted = name == "FlipMargin";
        let show = ["claim", "show", &id, "--card"];
        let explain = ["claim", "why", &id];
        let (_, card) = call(&world, &show, 0);
        let (_, why) = call(&world, &explain, 0);
        assert!(card.refusal().is_none() && why.refusal().is_none());
        let c = obj(card.data(), "card");
        let guard = obj(c, "decision_guard");
        assert_eq!(text(guard, "policy"), "OPEN-CLAIM-2 (FlipMargin only)");
        assert_eq!(text(guard, "term"), name);
        assert_eq!(guard.get("decision_registry"), Some(&JsonValue::Null));
        for data in [c, why.data()] {
            assert_eq!(
                data.get("decision_facing").and_then(JsonValue::as_bool),
                Some(admitted)
            );
        }
        assert_eq!(card.data().get("uu"), why.data().get("uu"));
        assert_eq!(
            card.untrusted().get("uu_text"),
            why.untrusted().get("uu_text")
        );
        assert_eq!(card.untrusted().get("uu_text").is_some(), term.is_some());
        if admitted {
            assert!(guard.get("code").is_none());
            assert_eq!(text(why.data(), "uu"), "FlipMargin");
        } else {
            assert_eq!(guard, obj(why.data(), "decision_guard"));
            assert_eq!(text(guard, "code"), "FDCARE-REF-491");
            assert_eq!(text(guard, "exit"), "7");
            assert_eq!(
                text(guard, "fix"),
                ClaimRefusalCode::UnbudgetedUnknowns.fix()
            );
            assert!(!text(guard, "reason").is_empty());
        }
        for args in [&show[..], &explain[..]] {
            let output = command(&world, args).output().unwrap();
            assert!(output.status.success(), "{args:?} {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(
                stdout.contains(text(guard, "policy")) && stdout.contains(name),
                "{stdout}"
            );
            assert_eq!(
                stdout.contains("decision-facing under G-UU"),
                admitted,
                "{stdout}"
            );
            assert_eq!(stdout.contains("FDCARE-REF-491"), !admitted, "{stdout}");
            if !admitted {
                assert!(
                    stdout.contains(text(guard, "reason")) && stdout.contains(text(guard, "fix"))
                );
            }
        }
    }
    assert_eq!(before, partition_bytes(&world.dir.join("ledger")));
}

#[test]
fn claim_reads_re_derive_explain_and_refuse_without_writing() {
    let world = provision();
    let (head_before, head) = call(&world, &["ledger", "head"], 0);
    let partition_before = partition_bytes(&world.dir.join("ledger"));
    let lane = world
        .claims
        .first(SeededRole::Absence)
        .and_then(|c| c.lane.clone())
        .unwrap();
    let leaf = world.id(SeededRole::Leaf, Some(&lane));
    let derived = world.id(SeededRole::Derived, None);
    let absence = world.id(SeededRole::Absence, None);
    let forged = world.id(SeededRole::Forged, None);
    let leaves = world
        .claims
        .claims
        .iter()
        .filter(|c| c.role == SeededRole::Leaf)
        .count();

    // claim show: the derived claim re-derives; its value carries unit, basis and vintage.
    let (show_bytes, show) = call(&world, &["claim", "show", &derived], 0);
    assert_eq!(show.anchor().heads, head.anchor().heads);
    let d = show.data();
    assert_eq!(text(d, "claim"), derived);
    assert_eq!(text(d, "measurand"), "tape.week1.oldest_snapshot_age");
    assert_eq!(
        (text(d, "evidence"), text(d, "color"), text(d, "state")),
        ("Derived", "Green", "known")
    );
    assert_eq!(text(obj(d, "repr"), "hi"), "8600000");
    assert_eq!(text(obj(d, "qty"), "unit"), "s");
    assert_eq!(text(obj(d, "qty"), "vintage"), "2026-W01");
    assert_eq!(text(obj(d, "provenance"), "parents"), leaves.to_string());
    assert_eq!(text(d, "uu"), "FlipMargin");
    assert!(text(show.untrusted(), "uu_text").contains(&lane));
    assert!(d.get("card").is_none());
    assert_eq!(show.next_actions()[0].command.verb, "claim why");

    // --card: range · class · flip margin, with the margin text fenced as untrusted.
    let (_, card) = call(&world, &["claim", "show", &derived, "--card"], 0);
    let c = obj(card.data(), "card");
    assert_eq!(text(c, "range"), "[8600000, 8600000] s (enclosure)");
    assert_eq!(text(c, "class"), "Derived");
    assert_eq!(text(c, "flip_margin"), "x-fdcare-untrusted/uu_text");
    // `units cards --card <id>` takes a value; on `claim show` the flag is a switch.
    let (_, valued) = call(&world, &["claim", "show", &derived, "--card=range"], 2);
    assert_eq!(
        refusal(&valued, 346),
        ("claim show".to_owned(), vec![derived.clone(), "--card".to_owned()])
    );

    // --as-of: in the validity box at the cut; 108 before it is available; 200 after the box.
    let cut = CUT_SECS.to_string();
    let (_, at_cut) = call(&world, &["claim", "show", &leaf, "--as-of", &cut], 0);
    assert_eq!(text(at_cut.data(), "evidence"), "Measured");
    assert_eq!(
        obj(at_cut.data(), "as_of").get("in_validity"),
        Some(&JsonValue::Bool(true))
    );
    let (_, early) = call(
        &world,
        &["claim", "show", &leaf, "--as-of", &(CUT_SECS - 1).to_string()],
        3,
    );
    assert_eq!(
        refusal(&early, 108),
        ("claim show".to_owned(), vec![leaf.clone(), "--as-of".to_owned(), cut.clone()])
    );
    let (_, late) = call(
        &world,
        &["claim", "show", &leaf, "--as-of=8600001"],
        3,
    );
    assert_eq!(refusal(&late, 200), ("claim why".to_owned(), vec![leaf.clone()]));
    let (_, bad_as_of) = call(&world, &["claim", "show", &leaf, "--as-of", "tomorrow"], 2);
    assert_eq!(refusal(&bad_as_of, 346), ("claim show".to_owned(), vec![leaf.clone()]));

    // claim why: the rules that set class, colour and state, and the cheapest mover.
    let (why_bytes, why) = call(&world, &["claim", "why", &derived], 0);
    let w = why.data();
    assert_eq!(text(obj(w, "class_rule"), "parents_meet"), "Measured");
    assert_eq!(text(obj(w, "class_rule"), "result"), "Derived");
    assert_eq!(text(obj(w, "colour_rule"), "parents_meet"), "Green");
    assert_eq!(text(obj(w, "weakest_input"), "evidence"), "Measured");
    assert_eq!(text(obj(w, "sets_value"), "domain_tag"), lane);
    assert_eq!(text(obj(w, "validity_edge"), "valid_to"), "1970-04-10T12:53:20Z");
    assert_eq!(why.next_actions()[0].command.verb, "tape show");
    assert_eq!(why.next_actions()[0].command.argv[0], "--source");
    let (_, why_absence) = call(&world, &["claim", "why", &absence], 0);
    assert_eq!(
        text(obj(why_absence.data(), "state_rule"), "absence"),
        "A2SensitiveNoneFound"
    );
    assert_eq!(why_absence.next_actions()[0].command.verb, "claim absence");

    // claim trace: every leaf one level down, each source joined to registries/sources.toml.
    let (trace_bytes, trace) = call(&world, &["claim", "trace", &derived], 0);
    let dag = arr(trace.data(), "dag");
    assert_eq!(dag.len(), leaves + 1);
    assert_eq!(arr(trace.data(), "parents").len(), leaves);
    let sources = arr(trace.data(), "sources");
    let per_node: usize = dag[1..]
        .iter()
        .map(|n| arr(n.as_object().unwrap(), "sources").len())
        .sum();
    assert!(sources.len() >= leaves);
    assert_eq!(sources.len(), per_node, "one source entry per leaf document reference");
    for source in sources {
        let s = source.as_object().unwrap();
        assert!(!text(s, "name").is_empty());
        assert!(!text(s, "tier").is_empty());
        assert_eq!(text(s, "digest").len(), 64);
    }
    for node in &dag[1..] {
        let n = node.as_object().unwrap();
        assert_eq!(text(n, "depth"), "1");
        assert_eq!(text(n, "producer"), "register:CELL-TAPE");
        let dep = arr(n, "record_deps")[0].as_str().unwrap();
        assert!(dep.starts_with("CELL-TAPE#"), "{dep}");
    }

    // claim absence: extent, q_min and decay, recounted at this anchor; decayed past 90 days.
    let (absence_bytes, abs) = call(&world, &["claim", "absence", &absence], 0);
    let a = abs.data();
    assert_eq!(text(a, "class"), "A2SensitiveNoneFound");
    assert_eq!(text(a, "effective_class"), "A2SensitiveNoneFound");
    assert_eq!(text(obj(a, "extent"), "lane"), lane);
    assert_eq!(text(a, "q_min_bps"), "10000");
    assert_eq!(text(obj(a, "decay"), "decay_days"), "90");
    assert_eq!(text(obj(a, "decay"), "register_events_since_recounted"), "0");
    assert_eq!(
        obj(a, "negative_update").get("admitted"),
        Some(&JsonValue::Bool(true))
    );
    let past = (CUT_SECS + 91 * 86_400).to_string();
    let (_, decayed) = call(&world, &["claim", "absence", &absence, "--as-of", &past], 0);
    assert_eq!(text(decayed.data(), "effective_class"), "A1Insensitive");
    assert_eq!(
        text(obj(decayed.data(), "negative_update"), "refusal"),
        "FDCARE-REF-209"
    );
    let (_, not_absence) = call(&world, &["claim", "absence", &leaf], 3);
    assert_eq!(refusal(&not_absence, 209), ("claim why".to_owned(), vec![leaf.clone()]));

    // units show and time show on real claims.
    let (units_bytes, units) = call(&world, &["units", "show", &derived], 0);
    assert_eq!(
        text(units.data(), "quantity_kind"),
        "duration[s] basis tape-cut-minus-capture vintage 2026-W01"
    );
    assert!(arr(units.data(), "registered_conversions").is_empty());
    let (time_bytes, time) = call(&world, &["time", "show", &leaf], 0);
    let t = time.data();
    assert_eq!(text(t, "available"), "1970-04-10T12:53:20Z");
    assert_eq!(text(obj(t, "recorded"), "cell"), "CELL-TAPE");
    assert_eq!(text(obj(t, "claim_record"), "cell"), "CELL-CLAIM");
    assert_eq!(
        obj(t, "decision_cut").get("available_at_decision"),
        Some(&JsonValue::Bool(true))
    );

    // A stored claim whose colour byte was raised does not re-derive: 238 naming the field.
    for verb in ["show", "why", "trace", "absence"] {
        let (_, forged_read) = call(&world, &["claim", verb, &forged], 8);
        let (fix_verb, fix_argv) = refusal(&forged_read, 238);
        assert_eq!((fix_verb.as_str(), fix_argv), ("cas get", vec![forged.clone()]));
        assert_eq!(
            text(obj(forged_read.data(), "rederivation"), "field"),
            "color"
        );
    }

    // Unknown ids: 346 with the nearest committed claim as a runnable fix.
    let mut near = derived.clone().into_bytes();
    near[20] = if near[20] == b'0' { b'1' } else { b'0' };
    let near = String::from_utf8(near).unwrap();
    let (_, unknown) = call(&world, &["claim", "why", &near], 2);
    assert_eq!(refusal(&unknown, 346), ("claim why".to_owned(), vec![derived.clone()]));
    assert_eq!(text(unknown.data(), "nearest"), derived);
    let (_, malformed) = call(&world, &["units", "show", "not-a-claim"], 2);
    assert_eq!(refusal(&malformed, 346).0, "units show");
    let (_, flag) = call(&world, &["claim", "trace", &derived, "--crad"], 2);
    refusal(&flag, 346);

    // Nothing above wrote: same head envelope, same partition bytes.
    let (head_after, _) = call(&world, &["ledger", "head"], 0);
    assert_eq!(head_before, head_after);
    assert!(partition_bytes(&world.dir.join("ledger")) == partition_before);

    let trace_log = fs::read_to_string(world.dir.join("claim-reads.jsonl")).unwrap();
    assert!(trace_log.contains("\"event\":\"claim_read_decision\",\"verb\":\"claim show\",\"decision\":\"verified\""));
    assert!(trace_log.contains("\"decision\":\"refused\",\"code\":\"FDCARE-REF-238\""));
    assert!(!trace_log.contains(TENANT));

    assert_goldens(&[
        ("claim_show.golden.json", &show_bytes, CLAIM_SHOW_GOLDEN),
        ("claim_why.golden.json", &why_bytes, CLAIM_WHY_GOLDEN),
        ("claim_trace.golden.json", &trace_bytes, CLAIM_TRACE_GOLDEN),
        ("claim_absence.golden.json", &absence_bytes, CLAIM_ABSENCE_GOLDEN),
        ("units_show.golden.json", &units_bytes, UNITS_SHOW_GOLDEN),
        ("time_show.golden.json", &time_bytes, TIME_SHOW_GOLDEN),
    ]);
}
