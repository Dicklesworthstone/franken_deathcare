//! BD-058: `ledger verify`, `ledger anchor`, `cas get|verify`, `cert show` and `replay` through
//! the built binary. The partition is a provisioned Sim world holding the real §10.4 week-1 tape;
//! its replay certificate is minted from a real replay of that tape, and a second copy has its
//! certified output altered by one bit. Envelopes are frozen as goldens, and the ledger head and
//! every partition byte are identical before and after the reads.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_cli::envelope::{Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::{Digest32, TenantId, WorldKind};
use fdcare_core::kernelctl::KernelRegistry;
use fdcare_core::registry::Milestone;
use fdcare_core::time::DcInstant;
use fdcare_ledger::cert::{Certificate, GitRev, SeedPlanId, TargetTriple, ToolchainId};
use fdcare_ledger::ledger::{CellId, CellMacKey, LedgerReader, LedgerWriter, NoopTraceSink};
use fdcare_ledger::replay::certified::{
    LEDGER_PROJECTION_KERNEL_IDS, ReplayBuild, replay_and_certify, store_replay_certificate,
};
use fdcare_ledger::tape::{CommittedTapeEntry, TapeRegistry, populate_section_10_4_week_1_tape};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const LEDGER_VERIFY_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/ledger_verify.golden.json");
const LEDGER_ANCHOR_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/ledger_anchor.golden.json");
const CAS_GET_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/cas_get.golden.json");
const CAS_VERIFY_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/cas_verify.golden.json");
const CERT_SHOW_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/cert_show.golden.json");
const REPLAY_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/replay.golden.json");
const TENANT: &str = "operator-reads";
const EPOCH: &str = "8640000";

struct World {
    dir: PathBuf,
    committed: Vec<CommittedTapeEntry>,
    certificate: Certificate,
    good: Digest32,
    tampered: Digest32,
}

fn sandbox() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!(
            "ledger-reads-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// Provision `sim:W-reads`: a tape cell with the real week-1 captures, an empty case cell, and two
/// stored replay certificates (the minted one and a copy with one output bit flipped).
fn provision() -> World {
    let dir = sandbox();
    let selector = WorldSelector::parse("sim:W-reads").unwrap();
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"bundle")).unwrap(),
    ])
    .unwrap();
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).unwrap();
    fs::write(
        dir.join("keys.toml"),
        format!(
            "tape = \"{}\"\ncase = \"{}\"\n",
            "57".repeat(32),
            "58".repeat(32)
        ),
    )
    .unwrap();
    let tenant = TenantId::mint(TENANT).unwrap();
    let keys = BTreeMap::from([
        (CellId::Tape, CellMacKey::from_bytes([0x57; 32])),
        (CellId::Case, CellMacKey::from_bytes([0x58; 32])),
    ]);
    let mut store = FilesystemStore::create(
        &dir.join("ledger"),
        StoreIdentity::new(selector.world().clone(), tenant),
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
        DcInstant::from_secs(8_600_000).unwrap(),
        DcInstant::EPOCH,
        &mut NoopTraceSink,
    )
    .unwrap();
    writer.close(&mut store).unwrap();

    let registry = KernelRegistry::from_toml(
        include_str!("../../../registries/kernels.toml"),
        include_str!("../../../registries/lifts.toml"),
        Milestone::M0,
    )
    .unwrap();
    let anchor = LedgerReader::new(WorldKind::Sim)
        .snapshot_closed_anchor(&mut store, &[CellId::Case, CellId::Tape], &mut NoopTraceSink)
        .unwrap();
    let build = ReplayBuild {
        code_rev: GitRev::parse("fixture-unrecorded").unwrap(),
        toolchain: ToolchainId::parse("nightly-2026-08-31").unwrap(),
        target: TargetTriple::parse("fixture-unrecorded").unwrap(),
        seed_plan: SeedPlanId::parse("no-draws").unwrap(),
    };
    let (_, certificate, anchor_bytes) = replay_and_certify(
        &mut store,
        WorldKind::Sim,
        &anchor,
        &LEDGER_PROJECTION_KERNEL_IDS,
        &registry,
        &build,
        &mut NoopTraceSink,
    )
    .unwrap();
    let good =
        store_replay_certificate(&mut store, WorldKind::Sim, &certificate, &anchor_bytes).unwrap();
    let mut tampered_cert = certificate.clone();
    let mut output = tampered_cert.output.into_bytes();
    output[0] ^= 1;
    tampered_cert.output = Digest32::from_bytes(output);
    let tampered =
        store_replay_certificate(&mut store, WorldKind::Sim, &tampered_cert, &anchor_bytes)
            .unwrap();
    drop(store);
    World {
        dir,
        committed,
        certificate,
        good,
        tampered,
    }
}

/// Run the binary with an explicit environment and verify the sealed envelope it prints.
fn call(world: &World, args: &[&str], exit: i32) -> (Vec<u8>, Envelope) {
    let out = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .args(args)
        .arg("--json")
        .env("FDCARE_WORLD", "sim:W-reads")
        .env("FDCARE_WORLD_CATALOG", world.dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", world.dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", world.dir.join("keys.toml"))
        .env("FDCARE_TENANT", TENANT)
        .env("FDCARE_TRACE_LOG", world.dir.join("ledger-reads.jsonl"))
        .env("SOURCE_DATE_EPOCH", EPOCH)
        .output()
        .unwrap();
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

fn obj(value: &JsonValue) -> &JsonObject {
    value.as_object().expect("object")
}

fn arr<'a>(o: &'a JsonObject, key: &str) -> &'a [JsonValue] {
    o.get(key)
        .and_then(JsonValue::as_array)
        .unwrap_or_else(|| panic!("{key} is not an array"))
}

fn refusal(envelope: &Envelope, code: u16) -> (String, Vec<String>) {
    let refusal = envelope.refusal().expect("refusal");
    assert_eq!(refusal.code.as_u16(), code);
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

/// Write every produced envelope under `target/test-logs/ledger-reads-goldens/` so a changed
/// golden can be reviewed, then compare each with its frozen bytes.
fn assert_goldens(produced: &[(&str, &[u8], &[u8])]) {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-logs/ledger-reads-goldens");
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
fn ledger_reads_verify_replay_and_refuse_without_writing() {
    let world = provision();
    let (head_before, head) = call(&world, &["ledger", "head"], 0);
    let partition_before = partition_bytes(&world.dir.join("ledger"));
    let last = world.committed.last().unwrap();
    let body = world.committed[0].body_digest.to_hex();

    // ledger verify: both provisioned cells, the tape head matches the writer's last receipt.
    let (verify_bytes, verify) = call(&world, &["ledger", "verify"], 0);
    assert_eq!(verify.anchor().heads, head.anchor().heads);
    let cells = arr(verify.data(), "cells");
    assert_eq!(cells.len(), 2);
    assert_eq!(text(obj(&cells[0]), "cell"), "CELL-CASE");
    assert_eq!(obj(&cells[0]).get("head_seq"), Some(&JsonValue::Null));
    let tape = obj(&cells[1]);
    assert_eq!(text(tape, "cell"), "CELL-TAPE");
    assert_eq!(text(tape, "head_seq"), last.seq.to_string());
    assert_eq!(text(tape, "head_digest"), last.record_digest.to_hex());
    assert_eq!(
        text(tape, "record_count"),
        world.committed.len().to_string()
    );
    assert_eq!(text(tape, "uncommitted_tail_bytes"), "0");
    assert_eq!(arr(verify.data(), "empty_cells").len(), 1);

    let (_, scoped) = call(&world, &["ledger", "verify", "--cell", "tape"], 0);
    assert_eq!(arr(scoped.data(), "cells").len(), 1);
    assert_eq!(scoped.anchor().heads, head.anchor().heads);

    // Unknown ids and flags: 346 with the nearest match as a runnable fix.
    let (_, typo) = call(&world, &["ledger", "verify", "--cell", "CELL-TAPX"], 2);
    assert_eq!(
        refusal(&typo, 346),
        ("ledger verify".to_owned(), vec!["--cell".to_owned(), "CELL-TAPE".to_owned()])
    );
    let (_, unprovisioned) = call(&world, &["ledger", "verify", "--cell", "trust"], 2);
    assert_eq!(refusal(&unprovisioned, 346).0, "ledger verify");
    let (_, sealed) = call(&world, &["ledger", "verify", "--cell", "gym"], 7);
    assert_eq!(sealed.refusal().unwrap().code.as_u16(), 618);
    let (_, flag) = call(&world, &["cas", "verify", &body, "--wrld"], 2);
    let (fix_verb, fix_argv) = refusal(&flag, 346);
    assert_eq!(fix_verb, "cas verify");
    assert!(fix_argv.contains(&"--world".to_owned()));

    // cas get / verify: real tape bodies, re-verified; bytes only under the untrusted fence.
    let (cas_get_bytes, cas_get) = call(&world, &["cas", "get", &body], 0);
    let content = text(cas_get.untrusted(), "content_hex");
    let raw: Vec<u8> = (0..content.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&content[i..i + 2], 16).unwrap())
        .collect();
    assert_eq!(Digest32::blake3(&raw).to_hex(), body);
    assert_eq!(text(cas_get.data(), "bytes"), raw.len().to_string());
    assert_eq!(
        cas_get.data().get("content_truncated"),
        Some(&JsonValue::Bool(false))
    );
    assert!(cas_get.data().get("content_hex").is_none());
    let (cas_verify_bytes, cas_verify) = call(&world, &["cas", "verify", &body], 0);
    assert_eq!(text(cas_verify.data(), "bytes"), raw.len().to_string());
    assert!(cas_verify.untrusted().entries().is_empty());

    let mut near = body.clone().into_bytes();
    near[10] = if near[10] == b'0' { b'1' } else { b'0' };
    let near = String::from_utf8(near).unwrap();
    let (_, missing) = call(&world, &["cas", "get", &near], 2);
    assert_eq!(
        refusal(&missing, 346),
        ("cas get".to_owned(), vec![body.clone()])
    );
    let (_, malformed) = call(&world, &["cas", "verify", "not-a-digest"], 2);
    assert_eq!(refusal(&malformed, 346).0, "cas verify");

    // cert show: the stored certificate, decoded, with the replay as its next step.
    let good = world.good.to_hex();
    let (cert_bytes, cert) = call(&world, &["cert", "show", &good], 0);
    assert_eq!(text(cert.data(), "class"), "Exact");
    assert_eq!(text(cert.data(), "output"), world.certificate.output.to_hex());
    assert_eq!(
        text(cert.data(), "certificate_digest"),
        world.certificate.certificate_digest().unwrap().to_hex()
    );
    let inputs = arr(cert.data(), "inputs");
    let anchor_ref = text(head.data(), "anchor_ref").to_owned();
    assert_eq!(inputs.len(), 1);
    assert!(anchor_ref.contains(inputs[0].as_str().unwrap()));
    assert_eq!(arr(cert.data(), "kernels").len(), 3);
    assert_eq!(cert.next_actions()[0].command.verb, "replay");
    assert_eq!(cert.next_actions()[0].command.argv, vec![good.clone()]);
    let (_, not_cert) = call(&world, &["cert", "show", &body], 2);
    let (fix_verb, fix_argv) = refusal(&not_cert, 346);
    assert_eq!(fix_verb, "cert show");
    assert!(fix_argv == [good.clone()] || fix_argv == [world.tampered.to_hex()]);

    // replay: match for the minted certificate; 236 for the altered one, both digests shown.
    let (replay_bytes, replay) = call(&world, &["replay", &good], 0);
    assert_eq!(text(replay.data(), "result"), "match");
    assert_eq!(text(replay.data(), "output"), world.certificate.output.to_hex());
    assert_eq!(
        text(replay.data(), "replayed_records"),
        world.committed.len().to_string()
    );
    assert_eq!(
        replay.data().get("anchor_is_current"),
        Some(&JsonValue::Bool(true))
    );
    assert_eq!(replay.anchor().heads, head.anchor().heads);
    let (_, diverged) = call(&world, &["replay", &world.tampered.to_hex()], 8);
    assert_eq!(
        refusal(&diverged, 236),
        ("cert show".to_owned(), vec![world.tampered.to_hex()])
    );
    let detail = obj(diverged.data().get("replay").unwrap());
    assert_eq!(text(detail, "result"), "diverged");
    assert_eq!(text(detail, "actual"), world.certificate.output.to_hex());
    assert_ne!(text(detail, "expected"), text(detail, "actual"));
    assert_eq!(
        text(detail, "kernels"),
        LEDGER_PROJECTION_KERNEL_IDS.join("+")
    );

    // ledger anchor is operator kind and not admitted at M0: its row stays proposed, so the
    // allowlist path refuses the agent (524, exit 8) and no handler opens the partition.
    let (anchor_bytes, anchor) = call(&world, &["ledger", "anchor"], 8);
    let anchor_refusal = anchor.refusal().expect("refusal");
    assert_eq!(anchor_refusal.code.as_u16(), 524);
    assert!(
        anchor_refusal.what.contains("'ledger anchor' is `proposed`"),
        "{}",
        anchor_refusal.what
    );

    // Nothing above wrote: same head envelope, same partition bytes.
    let (head_after, _) = call(&world, &["ledger", "head"], 0);
    assert_eq!(head_before, head_after);
    assert!(partition_bytes(&world.dir.join("ledger")) == partition_before);

    let trace = fs::read_to_string(world.dir.join("ledger-reads.jsonl")).unwrap();
    assert!(trace.contains("\"event\":\"certified_replay_match\""));
    assert!(trace.contains("\"event\":\"certified_replay_divergence\""));
    assert!(trace.contains("\"decision\":\"refused\",\"code\":\"FDCARE-REF-236\""));
    assert!(trace.contains("\"event\":\"verify_ok\""));
    assert!(!trace.contains(TENANT));

    assert_goldens(&[
        ("ledger_verify.golden.json", &verify_bytes, LEDGER_VERIFY_GOLDEN),
        ("ledger_anchor.golden.json", &anchor_bytes, LEDGER_ANCHOR_GOLDEN),
        ("cas_get.golden.json", &cas_get_bytes, CAS_GET_GOLDEN),
        ("cas_verify.golden.json", &cas_verify_bytes, CAS_VERIFY_GOLDEN),
        ("cert_show.golden.json", &cert_bytes, CERT_SHOW_GOLDEN),
        ("replay.golden.json", &replay_bytes, REPLAY_GOLDEN),
    ]);
}
