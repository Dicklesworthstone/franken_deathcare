//! Exercise the real Linux operator/agent filesystem boundary with synthetic Sim data.
//!
//! Compile as the ordinary build user. Run this explicitly ignored test executable
//! under sudo with FDCARE_OPERATOR_TEST=1 on an operator-controlled Linux VM.
//! An ordinary `cargo test` reports this test as ignored, never as a passed gate.
#![cfg(target_os = "linux")]

use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::Write,
    os::unix::{
        fs::{MetadataExt, PermissionsExt, chown},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use fdcare_claim::envelope::parse_dc_instant_rfc3339;
use fdcare_cli::envelope::{Envelope, EnvelopeClaimRepr, VerifyOptions};
use fdcare_core::{
    ids::{Digest32, ForecastId, MeasurandId, ModelFamilyId, Sha256, TenantId, WorldKind},
    rights::vintage::{
        ADAPTER_ID, AccessState, FreshnessState, OBSERVATION_HEADER, SourceManifest, capture_key,
        source_policy,
    },
    time::{CivilDate, DcInstant},
};
use fdcare_ledger::{
    forecast::{
        CutoffRule, ErrorAllocation, ErrorAllocationMethod, FiltrationSpec, ForecastDistribution,
        ForecastPurpose, ForecastRecord, ForecastRegistry, GuaranteeScope, LambdaRange,
        LossTransform, NullContract, NullDirection, Principal, PrincipalKind, RegistrationRule,
        ScoringRule, SegmentKey, SlotId, TestRegime, UpdateBlock, WitnessReceiptId,
        WitnessTimeBound,
    },
    ledger::{CellId, CellMacKey, LedgerReader, LedgerWriter, NoopTraceSink, RecordTime},
    source_resolver::{
        SourceOutcomeDomain, SourceResolverBinding, SourceSnapshot, resolve_source_snapshot,
    },
    tape::{QuestionId, Section10Lane, TapeRegistry, populate_section_10_4_week_1_tape},
    witness::{
        AcceptedTimeSource, AnchorFreshness, GitAnchorMintInput, GitAnchorToken,
        NullWitnessTraceSink, WitnessReceipt, WitnessVerifierKey, verify_witness_receipt,
        verify_witness_receipt_against_ledger,
    },
};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const ACTOR: u32 = 65_534;

#[derive(Clone, Copy, Debug)]
enum Prediction {
    Categorical,
    Interval,
    Quantiles,
}

impl Prediction {
    fn outcome(self) -> SourceOutcomeDomain {
        match self {
            Self::Categorical => SourceOutcomeDomain::Categorical {
                cutpoints_microunits: vec![300_000_000],
            },
            Self::Interval | Self::Quantiles => SourceOutcomeDomain::NumericMicrounits,
        }
    }

    fn rule(self) -> ScoringRule {
        match self {
            Self::Categorical => ScoringRule::Brier,
            Self::Interval => ScoringRule::Interval { level_bps: 8_000 },
            Self::Quantiles => ScoringRule::Wis {
                levels_bps: vec![8_000],
            },
        }
    }

    fn distribution(self, baseline: bool) -> ForecastDistribution {
        match self {
            Self::Categorical => ForecastDistribution::categorical_ppm(if baseline {
                vec![500_000, 500_000]
            } else {
                vec![600_000, 400_000]
            })
            .unwrap(),
            Self::Interval => ForecastDistribution::Interval {
                lo_ppm: if baseline { 298_000_000 } else { 300_000_000 },
                hi_ppm: if baseline { 302_000_000 } else { 301_000_000 },
                level_bps: 8_000,
            },
            Self::Quantiles => ForecastDistribution::Quantiles {
                pairs: if baseline {
                    vec![
                        (1_000, 298_000_000),
                        (5_000, 300_000_000),
                        (9_000, 302_000_000),
                    ]
                } else {
                    vec![
                        (1_000, 300_000_000),
                        (5_000, 300_500_000),
                        (9_000, 301_000_000),
                    ]
                },
            },
        }
    }

    fn losses(self) -> (f64, f64) {
        // Independent known answers at y=301.25: the 80% interval score is
        // width + 10 * outside distance; WIS weights median by 1/2 and IS by 1/10,
        // divides by 3/2, then rounds once to the nearest integer microunit.
        match self {
            Self::Categorical => (720_000.0, 500_000.0),
            Self::Interval => (3_500_000.0, 4_000_000.0),
            Self::Quantiles => (483_333.0, 683_333.0),
        }
    }
}

fn instant(seconds: i64) -> DcInstant {
    DcInstant::from_secs(seconds).unwrap()
}

fn record_time(seconds: i64) -> RecordTime {
    RecordTime::new(instant(seconds).as_micros(), "synthetic-operator-test", 0).unwrap()
}

fn mode(path: &Path, bits: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
}

fn protected_directory(path: &Path) {
    fs::create_dir(path).unwrap();
    mode(path, 0o755);
    assert_eq!(fs::symlink_metadata(path).unwrap().uid(), 0);
}

fn protected_file(path: &Path, bytes: &[u8]) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
    mode(path, 0o444);
    assert_eq!(fs::symlink_metadata(path).unwrap().uid(), 0);
}

fn grant_actor(path: &Path) {
    let metadata = fs::symlink_metadata(path).unwrap();
    assert!(!metadata.file_type().is_symlink());
    chown(path, Some(ACTOR), Some(ACTOR)).unwrap();
    mode(path, if metadata.is_dir() { 0o700 } else { 0o600 });
    if metadata.is_dir() {
        for child in fs::read_dir(path).unwrap() {
            grant_actor(&child.unwrap().path());
        }
    }
}

fn baseline_record(
    binding: &SourceResolverBinding,
    start: i64,
    prediction: Prediction,
) -> ForecastRecord {
    let lane = Section10Lane::CpiSegd02;
    let author = Principal::new(PrincipalKind::Baseline, "synthetic-seasonal-naive").unwrap();
    ForecastRecord {
        question: QuestionId::parse(&binding.question).unwrap(),
        slot: SlotId::parse(&binding.slot).unwrap(),
        author: author.clone(),
        lane: lane.lane_id(),
        segment: SegmentKey {
            family: ModelFamilyId::mint("synthetic-seasonal").unwrap(),
            estimand: binding.measurand.clone(),
            lane: lane.lane_id(),
            region: binding.region.clone(),
            horizon_days: binding.horizon_days,
            author,
        },
        measurand: MeasurandId::mint(&binding.measurand).unwrap(),
        world: WorldKind::Sim,
        purpose: ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".into(),
        },
        test_regime: TestRegime::SequentialEProcess,
        registration_rule: RegistrationRule::Strict,
        cutoff_rule: CutoffRule::StrictValidStart(instant(start + 100)),
        outcome_rule: lane.default_outcome_rule(),
        scoring_rule: prediction.rule(),
        null_contract: NullContract {
            filtration: FiltrationSpec::conditional("synthetic prior releases only").unwrap(),
            direction: NullDirection::AtMost { mu0_ppm: 500_000 },
            update_block: UpdateBlock::new("synthetic-month", 1).unwrap(),
            loss_transform: LossTransform::bounded("brier-loss").unwrap(),
            lambda: LambdaRange::new(0, 500_000).unwrap(),
            scope: GuaranteeScope::SingleLane,
            allocation: ErrorAllocation::new(500, ErrorAllocationMethod::SingleTest).unwrap(),
        },
        required_baselines: vec![],
        min_resolved_epochs_for_precision: 1,
        min_clusters_for_precision: 1,
        distribution: prediction.distribution(true),
        registered_at: instant(start + 10),
        code_digest: Digest32::blake3(b"synthetic-operator-test-code"),
        config_digest: binding.digest().unwrap(),
    }
}

fn witnessed_primary(
    store: &mut FilesystemStore,
    record: &ForecastRecord,
    root: &Path,
    start: i64,
) -> WitnessTimeBound {
    let reader = LedgerReader::new(WorldKind::Sim);
    let anchor = reader
        .snapshot_closed_anchor(store, &[CellId::Forecast], &mut NoopTraceSink)
        .unwrap();
    let body = record.content_digest().unwrap();
    let key = WitnessVerifierKey::derive_deterministic_for_sim(
        "synthetic-operator-test-witness",
        b"synthetic fixture; never an independent production witness",
    );
    let token = GitAnchorToken::mint_attested(
        &key,
        GitAnchorMintInput {
            remote_url: "https://synthetic.example.invalid/anchors.git".into(),
            ref_name: "refs/heads/synthetic-fixture".into(),
            commit_oid: "0123456789abcdef0123456789abcdef01234567".into(),
            batch_body: body,
            anchor_ref: anchor.to_anchor_ref().unwrap(),
            prior_remote_accepted: instant(start + 12),
            remote_received_at: instant(start + 13),
            accepted_source: AcceptedTimeSource::SimShimReceiveEvent,
            commit_author_time: None,
            commit_committer_time: None,
        },
    )
    .unwrap();
    let receipt = WitnessReceipt::from_git_anchor_token(body, anchor, &token).unwrap();
    let verified = verify_witness_receipt_against_ledger(
        &reader,
        store,
        &receipt,
        body,
        AnchorFreshness::RequireCurrentHead,
        &[],
        &key,
        true,
        &mut NoopTraceSink,
        &mut NullWitnessTraceSink,
    )
    .unwrap();
    assert!(verified.is_sim_witness);
    assert!(
        verify_witness_receipt(&receipt, body, None, &key, false, &mut NullWitnessTraceSink,)
            .is_err(),
        "a synthetic witness must never verify as a production witness"
    );
    protected_file(
        &root.join("synthetic-witness.receipt"),
        &receipt.to_canonical_bytes().unwrap(),
    );
    WitnessTimeBound {
        receipt_id: WitnessReceiptId::parse(format!("sim-{}", verified.receipt_id)).unwrap(),
        accepted_lo: *verified.accepted.lo(),
        accepted_hi: *verified.accepted.hi(),
        detached_token_digest: Digest32::blake3(&receipt.token),
        verified: true,
    }
}

fn capture(
    binding: &SourceResolverBinding,
    terms: &[u8],
    fetched: i64,
    value: i64,
) -> (SourceManifest, Vec<u8>) {
    let content = format!(
        "{OBSERVATION_HEADER}\n{},{},{},{},{},{value},observed\n",
        binding.question, binding.slot, binding.measurand, binding.region, binding.horizon_days
    )
    .into_bytes();
    let policy = source_policy(&binding.source_id, &binding.lane).unwrap();
    let content_digest = Digest32::blake3(&content);
    let terms_digest = Digest32::blake3(terms);
    let manifest = SourceManifest {
        wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
        content_len: Some(content.len() as u64),
        source_id: binding.source_id.clone(),
        resolver_lane: binding.lane.clone(),
        adapter: ADAPTER_ID.into(),
        endpoint_url: "https://api.bls.gov/publicAPI/v2/timeseries/data/".into(),
        fetched: instant(fetched),
        release_available_lo: instant(fetched - 10),
        pull_date_utc: CivilDate::from_unix_days(fetched.div_euclid(86_400)).unwrap(),
        data_vintage: binding.data_vintage.clone(),
        pop_vintage: None,
        content_digest,
        terms_digest,
        content_sha256: Sha256::digest(&content),
        terms_sha256: Sha256::digest(terms),
        rights: policy.rights(content_digest, terms_digest),
        lane: policy.licence_lane,
        edition: None,
        access: AccessState::OperatorControlled,
        acquisition: None,
        pii_stripped_attestation: None,
        freshness: FreshnessState::Current,
        max_age_seconds: policy.max_age_seconds,
    };
    manifest.verify_content(&content, terms).unwrap();
    (manifest, content)
}

fn source_binding(prediction: Prediction, terms: &[u8]) -> SourceResolverBinding {
    SourceResolverBinding {
        source_id: "2.04".into(),
        lane: "cpi-segd02".into(),
        data_vintage: "synthetic-test-v1".into(),
        population_vintage: None,
        adapter: ADAPTER_ID.into(),
        terms_sha256: Sha256::digest(terms),
        question: "q-synthetic-release".into(),
        slot: "synthetic-month".into(),
        measurand: "cpi.index".into(),
        region: "US".into(),
        horizon_days: 30,
        outcome: prediction.outcome(),
    }
}

fn test_keys() -> BTreeMap<CellId, CellMacKey> {
    BTreeMap::from([
        (CellId::Forecast, CellMacKey::from_bytes([0x42; 32])),
        (CellId::Tape, CellMacKey::from_bytes([0x37; 32])),
    ])
}

fn keys_toml() -> String {
    format!(
        "forecast = \"{}\"\ntape = \"{}\"\n",
        "42".repeat(32),
        "37".repeat(32)
    )
}

struct Fixture {
    root: PathBuf,
    primary: ForecastId,
    baseline: ForecastId,
    first_manifest: Digest32,
    later_manifest: Digest32,
    first_marker: PathBuf,
}

impl Fixture {
    fn new(prediction: Prediction) -> Self {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let start = i64::try_from(now.as_secs()).unwrap() - 300;
        let root = PathBuf::from(format!(
            "/var/lib/fdcare-source-test-{}-{}",
            std::process::id(),
            now.as_nanos()
        ));
        protected_directory(&root);
        let selector = WorldSelector::parse("sim:W-source-test").unwrap();
        let catalog = WorldCatalog::new(vec![
            WorldDescriptor::new(selector.clone(), Digest32::blake3(b"synthetic-source-test"))
                .unwrap(),
        ])
        .unwrap();
        protected_file(&root.join("catalog.toml"), catalog.to_toml().as_bytes());
        protected_file(&root.join("keys.toml"), keys_toml().as_bytes());
        let mut store = FilesystemStore::create(
            &root.join("ledger"),
            StoreIdentity::new(
                selector.world().clone(),
                TenantId::mint("synthetic-ops").unwrap(),
            ),
            test_keys(),
        )
        .unwrap();
        let terms = b"SYNTHETIC TEST FIXTURE. Public aggregate terms; no live publisher evidence.";
        let binding = source_binding(prediction, terms);
        let mut writer = LedgerWriter::open(
            &mut store,
            WorldKind::Sim,
            CellId::Forecast,
            1,
            &mut NoopTraceSink,
        )
        .unwrap();
        let mut registry = ForecastRegistry::new(WorldKind::Sim);
        let mut record = baseline_record(&binding, start, prediction);
        let baseline = registry
            .register(
                &mut store,
                &mut writer,
                record.clone(),
                None,
                record_time(start + 10),
                &mut NoopTraceSink,
            )
            .unwrap()
            .forecast_id;
        record.author = Principal::new(PrincipalKind::Agent, "synthetic-forecaster").unwrap();
        record.segment.author = record.author.clone();
        record.purpose = ForecastPurpose::ProspectivePrimary;
        record.required_baselines = vec!["seasonal-naive".into()];
        record.distribution = prediction.distribution(false);
        record.registered_at = instant(start + 11);
        let witness = witnessed_primary(&mut store, &record, &root, start);
        let primary = registry
            .register_prospective(
                &mut store,
                &mut writer,
                record,
                Some(witness),
                record_time(start + 11),
                &mut NoopTraceSink,
            )
            .unwrap()
            .forecast_id;
        assert!(registry.get(&primary).unwrap().witness.is_some());
        writer.close(&mut store).unwrap();
        let partition = store.partition_path().to_owned();
        drop(store);

        let ingest = root.join("ingest");
        protected_directory(&ingest);
        for subdir in ["objects", "manifests", "first", "latest"] {
            protected_directory(&ingest.join(subdir));
        }
        protected_file(
            &ingest
                .join("objects")
                .join(Digest32::blake3(terms).to_hex()),
            terms,
        );
        let mut digests = Vec::new();
        for (fetched, value) in [(start + 120, 301_250_000), (start + 130, 299_000_000)] {
            let (manifest, content) = capture(&binding, terms, fetched, value);
            let digest = manifest.digest().unwrap();
            let object = ingest
                .join("objects")
                .join(manifest.content_digest.to_hex());
            protected_file(&object, &content);
            // The native publisher retains this same-inode staging alias. A
            // protected hard link must remain readable by the separated consumer.
            fs::hard_link(
                &object,
                ingest.join("objects").join(format!(".pending-{value}")),
            )
            .unwrap();
            assert_eq!(fs::metadata(&object).unwrap().nlink(), 2);
            protected_file(
                &ingest
                    .join("manifests")
                    .join(format!("{}.jsonl", digest.to_hex())),
                &manifest.to_canonical_bytes().unwrap(),
            );
            digests.push(digest);
        }
        let key = capture_key(&binding.source_id, &binding.lane, &binding.data_vintage).to_hex();
        let first_marker = ingest.join("first").join(format!("{key}.ref"));
        protected_file(
            &first_marker,
            format!("{}\n", digests[0].to_hex()).as_bytes(),
        );
        protected_file(
            &ingest.join("latest").join(format!("{key}.ref")),
            format!("{}\n", digests[1].to_hex()).as_bytes(),
        );
        protected_file(
            &partition.join("source-resolver.toml"),
            format!("ingest_root = \"{}\"\n", ingest.display()).as_bytes(),
        );
        protected_directory(&partition.join("forecast-resolvers"));
        protected_file(
            &partition
                .join("forecast-resolvers")
                .join(format!("{}.json", binding.digest().unwrap().to_hex())),
            &binding.to_canonical_bytes().unwrap(),
        );
        // Keep the partition and its configuration operator-owned. Grant writes
        // solely to the ledger's explicitly mutable files and subdirectories.
        mode(&root.join("ledger"), 0o755);
        mode(&partition, 0o755);
        mode(&partition.join("identity"), 0o444);
        for name in ["cas", "cas.lock", "cells"] {
            grant_actor(&partition.join(name));
        }
        protected_directory(&root.join("logs"));
        grant_actor(&root.join("logs"));
        fs::copy(env!("CARGO_BIN_EXE_fdcare"), root.join("fdcare")).unwrap();
        mode(&root.join("fdcare"), 0o755);
        Self {
            root,
            primary,
            baseline,
            first_manifest: digests[0],
            later_manifest: digests[1],
            first_marker,
        }
    }

    fn invoke(&self, uid: u32, args: &[&str], override_root: Option<&Path>, exit: i32) -> Envelope {
        let mut command = Command::new(self.root.join("fdcare"));
        command
            .env_clear()
            .uid(uid)
            .gid(uid)
            .current_dir(&self.root)
            .env("FDCARE_WORLD_CATALOG", self.root.join("catalog.toml"))
            .env("FDCARE_WORLD", "sim:W-source-test")
            .env("FDCARE_STORE_ROOT", self.root.join("ledger"))
            .env("FDCARE_STORE_KEYS", self.root.join("keys.toml"))
            .env("FDCARE_TENANT", "synthetic-ops")
            .env(
                "FDCARE_TRACE_LOG",
                self.root.join(format!("logs/forecast-resolve-{uid}.jsonl")),
            )
            .args(args)
            .args((!args.contains(&"--json")).then_some("--json"));
        if args.get(1) == Some(&"resolve") {
            // Resolution must read its own actual clock, regardless of this
            // deterministic-read setting. A clock of 1 precedes every capture.
            command.env("SOURCE_DATE_EPOCH", "1");
        }
        if let Some(path) = override_root {
            command.env("FDCARE_INGEST_ROOT", path);
        }
        let output = command.output().unwrap();
        let stdout = std::str::from_utf8(&output.stdout).unwrap();
        assert_eq!(
            output.status.code(),
            Some(exit),
            "{stdout}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        Envelope::decode_and_verify(
            stdout.trim(),
            &VerifyOptions {
                require_certificate: true,
                ..Default::default()
            },
        )
        .unwrap()
    }

    fn follow(&self, receipt: &Envelope, verb: &str, selector: &[&str]) -> Envelope {
        let cmd = &receipt.next_actions().first().expect("read action").command;
        assert_eq!(cmd.program, "fdcare");
        assert_eq!(cmd.verb, verb);
        let mut expected = selector.to_vec();
        expected.extend(["--world", "sim:W-source-test", "--json"]);
        assert_eq!(cmd.argv, expected);
        let args: Vec<_> = cmd
            .verb
            .split_whitespace()
            .chain(cmd.argv.iter().map(String::as_str))
            .collect();
        let result = self.invoke(ACTOR, &args, None, 0);
        assert_eq!(result.verb(), verb);
        assert_eq!(receipt.anchor().heads, result.anchor().heads);
        result
    }

    fn assert_resolution_time(&self, receipt: &Envelope) {
        let selector = WorldSelector::parse("sim:W-source-test").unwrap();
        let mut store = FilesystemStore::open_read_only(
            &self.root.join("ledger"),
            StoreIdentity::new(
                selector.world().clone(),
                TenantId::mint("synthetic-ops").unwrap(),
            ),
            test_keys(),
        )
        .unwrap();
        let resolution = receipt
            .data()
            .get("resolution")
            .unwrap()
            .as_object()
            .unwrap();
        let seq = resolution
            .get("forecast_resolution_seq")
            .unwrap()
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap();
        let records = LedgerReader::new(WorldKind::Sim)
            .read_committed_records(&mut store, CellId::Forecast, &mut NoopTraceSink)
            .unwrap();
        let record = records.iter().find(|r| r.seq == seq).unwrap();
        let time =
            parse_dc_instant_rfc3339(receipt.anchor().as_of.as_deref().unwrap(), "resolution")
                .unwrap();
        assert_eq!(time.as_micros(), record.recorded.instant_us);
    }
}

// No privileged provisioning here. The library commits the synthetic source.
// Both subsequent reads run as the ordinary test user, in separate processes.
#[test]
fn score_links_exact_documented_capture_until_a_metadata_only_vintage_arrives() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-logs")
        .join(format!(
            "score-rights-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let world = "sim:W-source-test";
    let selector = WorldSelector::parse(world).unwrap();
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"score-rights")).unwrap(),
    ])
    .unwrap();
    fs::write(root.join("catalog.toml"), catalog.to_toml()).unwrap();
    fs::write(root.join("keys.toml"), keys_toml()).unwrap();
    let identity = StoreIdentity::new(
        selector.world().clone(),
        TenantId::mint("synthetic-ops").unwrap(),
    );
    let ledger = root.join("ledger");
    let mut store = FilesystemStore::create(&ledger, identity.clone(), test_keys()).unwrap();
    let start = 1_790_000_000;
    let terms = b"Synthetic CPI terms for a retained Sim capture.";
    let prediction = Prediction::Categorical;
    let binding = source_binding(prediction, terms);
    let mut sink = NoopTraceSink;
    let mut forecast =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink).unwrap();
    let id = ForecastRegistry::new(WorldKind::Sim)
        .register(
            &mut store,
            &mut forecast,
            baseline_record(&binding, start, prediction),
            None,
            record_time(start + 10),
            &mut sink,
        )
        .unwrap()
        .forecast_id;
    let mut tape =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink).unwrap();
    let (manifest, content) = capture(&binding, terms, start + 120, 301_250_000);
    let outcome = resolve_source_snapshot(
        &mut store,
        &mut forecast,
        &mut tape,
        &id,
        &binding,
        SourceSnapshot {
            manifest: &manifest.to_canonical_bytes().unwrap(),
            content: &content,
            terms,
        },
        instant(start + 130),
        record_time(start + 130),
        &mut sink,
    )
    .unwrap();
    forecast.close(&mut store).unwrap();
    tape.close(&mut store).unwrap();
    drop(store);

    let read = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_fdcare"))
            .env_clear()
            .env("FDCARE_WORLD_CATALOG", root.join("catalog.toml"))
            .env("FDCARE_STORE_ROOT", &ledger)
            .env("FDCARE_STORE_KEYS", root.join("keys.toml"))
            .env("FDCARE_TENANT", "synthetic-ops")
            .env("FDCARE_TRACE_LOG", root.join("reads.jsonl"))
            .env("SOURCE_DATE_EPOCH", (start + 150).to_string())
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        Envelope::decode_and_verify(
            std::str::from_utf8(&output.stdout).unwrap().trim(),
            &VerifyOptions {
                require_certificate: true,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let args = ["forecast", "score", id.as_str(), "--world", world, "--json"];
    let score = read(&args);
    let entry = outcome.tape_entry_id.to_string();
    assert!(
        score
            .claims()
            .first()
            .expect("scored loss")
            .provenance
            .evidence_refs
            .contains(&entry)
    );
    let cmd = &score.next_actions().first().expect("rights action").command;
    assert_eq!(cmd.program, "fdcare");
    assert_eq!(cmd.verb, "data rights show");
    assert_eq!(
        cmd.argv,
        ["--artifact", entry.as_str(), "--world", world, "--json"]
    );
    let argv: Vec<_> = cmd
        .verb
        .split_whitespace()
        .chain(cmd.argv.iter().map(String::as_str))
        .collect();
    let rights = read(&argv);
    assert_eq!(rights.anchor().heads, score.anchor().heads);
    let sources = rights.data().get("sources").unwrap().as_object().unwrap();
    assert_eq!(
        sources.get("artifact").unwrap().as_str(),
        Some(entry.as_str())
    );

    let mut store = FilesystemStore::open_read_write(&ledger, identity, test_keys()).unwrap();
    let mut writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink).unwrap();
    let mut history = TapeRegistry::open(&mut store, WorldKind::Sim, &mut sink).unwrap();
    populate_section_10_4_week_1_tape(
        &mut history,
        &mut store,
        &mut writer,
        instant(start + 140),
        instant(start + 140),
        &mut sink,
    )
    .unwrap();
    writer.close(&mut store).unwrap();
    drop(store);
    let mixed = read(&args);
    assert_eq!(mixed.claims(), score.claims());
    assert!(mixed.next_actions().is_empty());
}

#[test]
#[ignore = "requires sudo provisioning on an initial-namespace Linux VM; run explicitly in CI"]
fn operator_capture_resolves_through_cli_without_caller_authority() {
    assert_eq!(
        std::env::var("FDCARE_OPERATOR_TEST").as_deref(),
        Ok("1"),
        "explicit operator test opt-in is required"
    );
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let uids = status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .unwrap();
    assert!(
        uids.split_whitespace().eq(["0", "0", "0", "0"]),
        "run this test binary under sudo for real root-owned provisioning"
    );
    for path in ["/proc/self/uid_map", "/proc/self/gid_map"] {
        assert!(
            fs::read_to_string(path)
                .unwrap()
                .split_whitespace()
                .eq(["0", "0", "4294967295"]),
            "unsupported remapped namespace: {path}"
        );
    }
    let probe = Command::new("/bin/cat")
        .env_clear()
        .uid(ACTOR)
        .gid(ACTOR)
        .arg("/proc/self/status")
        .output()
        .unwrap();
    assert!(probe.status.success());
    let actor_status = std::str::from_utf8(&probe.stdout).unwrap();
    for (field, expected) in [("Uid:", vec!["65534"; 4]), ("Gid:", vec!["65534"; 4])] {
        let values = actor_status
            .lines()
            .find_map(|line| line.strip_prefix(field))
            .unwrap();
        assert!(
            values.split_whitespace().eq(expected),
            "child retained root credentials: {field}"
        );
    }
    for field in ["CapInh:", "CapPrm:", "CapEff:", "CapAmb:"] {
        let value = actor_status
            .lines()
            .find_map(|line| line.strip_prefix(field))
            .unwrap()
            .trim();
        assert_eq!(
            u64::from_str_radix(value, 16).unwrap(),
            0,
            "child retained {field}"
        );
    }
    let groups = actor_status
        .lines()
        .find_map(|line| line.strip_prefix("Groups:"))
        .unwrap();
    assert!(
        !groups.split_whitespace().any(|group| group == "0"),
        "child retained root's supplementary group"
    );

    for prediction in [
        Prediction::Categorical,
        Prediction::Interval,
        Prediction::Quantiles,
    ] {
        check_operator_round_trip(prediction);
    }
}

fn check_operator_round_trip(prediction: Prediction) {
    let fixture = Fixture::new(prediction);
    let args = ["forecast", "resolve", fixture.primary.as_str()];
    for (uid, override_root) in [(0, None), (ACTOR, Some(fixture.root.join("logs")))] {
        let refusal = fixture.invoke(uid, &args, override_root.as_deref(), 7);
        assert_eq!(refusal.refusal().unwrap().code.as_u16(), 318);
    }
    let first = fixture.invoke(ACTOR, &args, None, 0);
    fixture.assert_resolution_time(&first);
    let resolution = first.data().get("resolution").unwrap().as_object().unwrap();
    assert_eq!(resolution.get("kind").unwrap().as_str(), Some("first"));
    assert_eq!(
        resolution.get("source_manifest_digest").unwrap().as_str(),
        Some(fixture.first_manifest.to_hex().as_str())
    );
    assert_ne!(fixture.first_manifest, fixture.later_manifest);
    let score = fixture.follow(&first, "forecast score", &[fixture.primary.as_str()]);
    let entry = resolution.get("tape_entry_id").unwrap().as_str().unwrap();
    assert!(
        score
            .claims()
            .first()
            .expect("scored loss")
            .provenance
            .evidence_refs
            .iter()
            .any(|id| id == entry)
    );
    let rights = fixture.follow(&score, "data rights show", &["--artifact", entry]);
    let sources = rights.data().get("sources").unwrap().as_object().unwrap();
    assert_eq!(sources.get("artifact").unwrap().as_str(), Some(entry));
    let repeated = fixture.invoke(ACTOR, &args, None, 0);
    assert_eq!(
        first.data(),
        repeated.data(),
        "retry changed the committed resolution"
    );
    assert_eq!(
        first.anchor().heads,
        repeated.anchor().heads,
        "retry appended ledger entries"
    );
    assert_eq!(
        fs::read_to_string(&fixture.first_marker).unwrap(),
        format!("{}\n", fixture.first_manifest.to_hex())
    );

    let baseline = fixture.invoke(
        ACTOR,
        &["forecast", "resolve", fixture.baseline.as_str()],
        None,
        0,
    );
    fixture.assert_resolution_time(&baseline);
    assert_eq!(
        first
            .anchor()
            .heads
            .iter()
            .find(|head| head.cell == "CELL-TAPE"),
        baseline
            .anchor()
            .heads
            .iter()
            .find(|head| head.cell == "CELL-TAPE"),
        "baseline resolution duplicated the immutable source tape entry"
    );
    let (primary_loss, baseline_loss) = prediction.losses();
    for (id, loss) in [
        (&fixture.primary, primary_loss),
        (&fixture.baseline, baseline_loss),
    ] {
        let score = fixture.invoke(ACTOR, &["forecast", "score", id.as_str()], None, 0);
        assert_eq!(
            score.data().get("score_status").unwrap().as_str(),
            Some("scored")
        );
        assert_eq!(score.claims().len(), 1);
        let claim = &score.claims()[0];
        let EnvelopeClaimRepr::Interval { lo, hi, .. } = &claim.repr else {
            panic!("expected the source-derived proper loss interval");
        };
        assert_eq!((*lo, *hi), (Some(loss), Some(loss)));
        assert!(
            claim.provenance.synthetic,
            "synthetic fixture was mislabeled as live evidence"
        );
    }
    println!("synthetic operator CLI fixture: {}", fixture.root.display());
}
