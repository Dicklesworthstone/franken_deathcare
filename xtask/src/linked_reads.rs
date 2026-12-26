//! `e2e:m0-linked-reads` (plan §39.2, WP-23): one authenticated observation, read by following the
//! commands `fdcare` prints.
//!
//! The seed files six synthetic WONDER releases of two bases and plans four forecasts from the
//! literal tables below, and `fdcare-lab` commits them to Sim ledgers. Three chains start with one
//! command and take the rest from `next_actions`: source status to each basis's history, to its last
//! revision, to the rights of a capture; Tape status to its captures; forecast lanes to the due queue
//! and the ledger. The ledger prints which forecast is scored, and `forecast score` is typed with
//! that identity. Earlier revisions and earlier cuts are typed too. What comes back is compared row
//! by row, in order, with what the tables say. Beside the main store lie copies that differ in one
//! event, so that an old continuation, an unfinished clock, a changed term or a later suppression
//! meets the store it needs. No phase writes, and the last one compares every file with the first.
//!
//! The scored forecast was settled by the seed, through the library call behind the operator's
//! command. `fdcare forecast resolve` itself answers only a provisioned operator; here it is asked by
//! somebody else and refuses.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_claim::envelope::{
    Envelope, EnvelopeClaimRepr, JsonObject, JsonValue as Field, VerifyOptions,
    format_dc_instant_rfc3339,
};
use fdcare_core::ids::{Digest32, Sha256, SourceId, VintageRef};
use fdcare_core::rights::source_manifest::ManifestVersion;
use fdcare_core::rights::vintage::{ADAPTER_ID, OBSERVATION_HEADER, SourceManifest, source_policy};
use fdcare_core::rights::{AccessState, FreshnessState};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_ledger::tape::{LaneId, LaneState, SnapshotId, TapeEntry};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
use fdcare_world::demand::{DemandArchive, DemandSource};

use crate::demand::{tree_digest, write};
use crate::e2e::{Expect, JsonValue, Script, Step};

type Output = (i32, String, String);

const DIR: &str = "linked-reads";
const TRACE_LOG: &str = "linked-reads-trace/fdcare-trace.jsonl";
const WORLD: &str = "sim:W-linked-reads";
const OTHER_WORLD: &str = "sim:W-other-linked-reads";
const TENANT: &str = "linked-reader";
const OTHER_TENANT: &str = "somebody-else";
const WONDER: &str = "cdc-wonder-1.02";
const RESIDENCE: DemandSource = DemandSource::WonderProvisionalResidence;
const OCCURRENCE: DemandSource = DemandSource::WonderProvisionalOccurrence;
const BASES: [(DemandSource, &str); 2] = [(RESIDENCE, "Residence"), (OCCURRENCE, "Occurrence")];
/// When the reads begin. A followed command runs later and still answers for this second.
const OBSERVED: i64 = 1_000;
const LATER: i64 = 1_000_000;
const SLOTS: [&str; 2] = ["month-a", "month-b"];
/// A capture is recorded one second after its release.
const RELEASES: [Release; 6] = [
    release("res-1", RESIDENCE, 100, [4211, 5322]),
    release("occ-1", OCCURRENCE, 150, [6117, 7228]),
    release("res-2", RESIDENCE, 200, [4187, 5390]),
    release("res-3", RESIDENCE, 300, [4203, 5401]),
    release("occ-2", OCCURRENCE, 350, [6120, 7219]),
    release("res-4", RESIDENCE, 400, [4206, 5399]),
];
/// A release of one more store. Beside these counts it suppresses a cell of another state.
const LATE: Release = release("res-late", RESIDENCE, 500, [4199, 4198]);
/// Filed under other terms in one more store.
const TERMS: Release = release("occ-terms", OCCURRENCE, 500, [6130, 7240]);
/// The start of the settled month. Its thirty days end, and twelve weeks pass, at second 90, so
/// `res-1` is the first release that may settle it.
const SETTLED_FROM: i64 = 90 - (30 + 12 * 7) * 86_400;
/// Name, basis, registered, cutoff. The first two freeze a month of `res-1` each when they are
/// registered. `res-1` settles the first at second 130. The second has only begun by then.
const FORECASTS: [(&str, DemandSource, i64, i64); 4] = [
    ("settled", RESIDENCE, SETTLED_FROM - 80, SETTLED_FROM),
    ("due-residence", RESIDENCE, 20, 500),
    ("due-occurrence", OCCURRENCE, 30, 600),
    ("not-yet", RESIDENCE, 40, 4_070_908_800),
];
/// The cut of the availability phase, and three captures that end one microsecond apart around it.
const CUT: i64 = 600;
const EDGES: [(&str, i64); 3] = [("edge-before", -1), ("edge-at", 0), ("edge-after", 1)];
/// A release counts as current for this long; at the end of it, it no longer does.
const CURRENT_FOR: i64 = 45 * 86_400;
const DENSE: u64 = 45;
const DENSE_FROM: u64 = 5000;
const LOSS_PPM: u64 = 510_826;
const LIMITS: [&str; 3] = ["1", "2", "1000"];
const USAGE: &str = "Usage: xtask linked-reads-fixture <seed|histories|captures|forecasts|counts|availability|clocks|dense|saved|stale|boundary|terms|suppressed|archive|resolver|unchanged>\n";

#[derive(Clone, Copy)]
struct Release {
    name: &'static str,
    basis: DemandSource,
    at: i64,
    counts: [u64; 2],
}

const fn release(name: &'static str, basis: DemandSource, at: i64, counts: [u64; 2]) -> Release {
    Release {
        name,
        basis,
        at,
        counts,
    }
}

impl Release {
    fn rows(&self) -> Vec<(String, &'static str, String)> {
        SLOTS
            .into_iter()
            .zip(self.counts)
            .map(|(slot, count)| (slot.to_owned(), "US-TX", observed(count)))
            .collect()
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn ensure(ok: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what()) }
}

/// Where `seen` first leaves `expected`. Equal numbers of rows prove nothing by themselves.
fn same_rows(what: &str, expected: &[String], seen: &[String]) -> Result<(), String> {
    for (at, (want, got)) in expected.iter().zip(seen).enumerate() {
        ensure(want == got, || {
            format!("{what}: row {at} is {got}, not {want}")
        })?;
    }
    ensure(expected.len() == seen.len(), || {
        format!("{what}: {} rows, not {}", seen.len(), expected.len())
    })
}

/// One synthetic release as an operator would file it.
struct Filed {
    manifest: SourceManifest,
    content: Vec<u8>,
    terms: Vec<u8>,
}

fn filed(
    vintage: &str,
    basis: DemandSource,
    at: i64,
    rows: &[(String, &str, String)],
) -> Result<Filed, String> {
    let mut text = format!("{OBSERVATION_HEADER}\n");
    for (slot, region, value) in rows {
        let measurand = basis.measurand();
        writeln!(text, "q-deaths,{slot},{measurand},{region},30,{value}").map_err(err)?;
    }
    let content = text.into_bytes();
    let terms = b"Synthetic confirmed source terms; no publisher evidence".to_vec();
    let (content_digest, terms_digest) = (Digest32::blake3(&content), Digest32::blake3(&terms));
    let policy = source_policy("1.02", basis.lane()).map_err(err)?;
    let manifest = SourceManifest {
        wire_version: ManifestVersion::V2,
        content_len: Some(content.len() as u64),
        source_id: "1.02".into(),
        resolver_lane: basis.lane().into(),
        adapter: ADAPTER_ID.into(),
        endpoint_url: "https://wonder.cdc.gov/synthetic".into(),
        fetched: DcInstant::from_secs(at + 1).map_err(err)?,
        release_available_lo: DcInstant::from_secs(at).map_err(err)?,
        pull_date_utc: CivilDate::from_unix_days((at + 1).div_euclid(86_400)).map_err(err)?,
        data_vintage: vintage.into(),
        pop_vintage: Some("PEP-2025".into()),
        content_digest,
        terms_digest,
        content_sha256: Sha256::digest(&content),
        terms_sha256: Sha256::digest(&terms),
        rights: policy.rights(content_digest, terms_digest),
        lane: policy.licence_lane,
        edition: Some("synthetic-edition-a".into()),
        access: AccessState::OperatorControlled,
        acquisition: None,
        pii_stripped_attestation: None,
        freshness: FreshnessState::Current,
        max_age_seconds: policy.max_age_seconds,
    };
    Ok(Filed {
        manifest,
        content,
        terms,
    })
}

/// A count as a capture spells it, in millionths.
fn observed(count: u64) -> String {
    format!("{count}000000,observed")
}

impl Filed {
    fn of(release: &Release) -> Result<Self, String> {
        filed(release.name, release.basis, release.at, &release.rows())
    }

    /// The same source under other terms. Only the first manifest version can say so.
    fn with_other_terms(mut self) -> Result<Self, String> {
        self.terms = b"Revised terms for the same underlying publisher source".to_vec();
        let manifest = &mut self.manifest;
        manifest.wire_version = ManifestVersion::V1;
        manifest.content_len = None;
        manifest.terms_digest = Digest32::blake3(&self.terms);
        manifest.terms_sha256 = Sha256::digest(&self.terms);
        manifest.rights = source_policy(&manifest.source_id, &manifest.resolver_lane)
            .map_err(err)?
            .rights(manifest.content_digest, manifest.terms_digest);
        Ok(self)
    }

    fn write(&self, dir: &Path, stem: &str) -> Result<(), String> {
        let manifest = self.manifest.to_canonical_bytes().map_err(err)?;
        for (kind, bytes) in [
            ("manifest", &manifest),
            ("content", &self.content),
            ("terms", &self.terms),
        ] {
            write(&dir.join(format!("captures/{stem}.{kind}")), bytes)?;
        }
        Ok(())
    }

    /// The identity its Tape entry must have.
    fn entry_id(&self) -> Result<String, String> {
        let m = &self.manifest;
        let digest = m.digest().map_err(err)?;
        let entry = TapeEntry {
            source: SourceId::mint(WONDER).map_err(err)?,
            lane: LaneId::parse(m.resolver_lane.clone()).map_err(err)?,
            vintage: VintageRef::mint(&format!("1.02:{}", m.data_vintage)).map_err(err)?,
            population_vintage: Some(VintageRef::mint("PEP-2025").map_err(err)?),
            snapshot: SnapshotId::parse(format!("source-{digest}")).map_err(err)?,
            manifest_digest: digest,
            content_digest: m.content_digest,
            terms_digest: m.terms_digest,
            captured: m.fetched,
            release_available_lo: m.release_available_lo,
            endpoint_url: m.endpoint_url.clone(),
            lane_state: LaneState::Live,
        };
        Ok(entry.entry_id().map_err(err)?.to_string())
    }
}

/// The entry identities of the main store's captures, in ledger order, of one basis or of both.
fn entries(basis: Option<DemandSource>) -> Result<Vec<String>, String> {
    RELEASES
        .iter()
        .filter(|release| basis.is_none_or(|basis| release.basis == basis))
        .map(|release| Filed::of(release)?.entry_id())
        .collect()
}

fn captured(stem: &str, at: i64, bound: i64) -> String {
    format!("capture\t{stem}\t{}\t{bound}\n", at * 1_000_000)
}

fn case(at: i64, bound: i64) -> String {
    format!("case\t{}\t{bound}\n", at * 1_000_000)
}

/// What happened in the main store.
fn main_plan() -> String {
    let mut plan = String::new();
    for (name, basis, registered, cutoff) in FORECASTS {
        let lane = basis.lane();
        plan += &format!("forecast\t{name}\t{lane}\t{registered}\t{cutoff}");
        match name {
            "settled" => plan += &format!("\tres-1\t{}", SLOTS[0]),
            "due-residence" => plan += &format!("\tres-1\t{}", SLOTS[1]),
            _ => {}
        }
        plan.push('\n');
    }
    for release in RELEASES {
        plan += &captured(release.name, release.at + 1, 0);
        if release.name == "res-1" {
            plan += "resolve\tsettled\t130\nrefused\tdue-residence\t234\t140\n";
        }
    }
    plan
}

fn seed(dir: &Path, repo_root: &Path) -> Result<Output, String> {
    let data = Digest32::blake3(b"synthetic world of the linked reads");
    let descriptor = |world: &str| {
        WorldDescriptor::new(WorldSelector::parse(world).map_err(err)?, data).map_err(err)
    };
    let worlds = WorldCatalog::new(vec![descriptor(WORLD)?, descriptor(OTHER_WORLD)?])
        .map_err(err)?
        .to_toml();
    write(&dir.join("worlds.toml"), worlds.as_bytes())?;
    let keys: String = [("tape", "91"), ("forecast", "42"), ("case", "92")]
        .map(|(cell, byte)| format!("{cell} = \"{}\"\n", byte.repeat(32)))
        .concat();
    write(&dir.join("keys.toml"), keys.as_bytes())?;

    for release in &RELEASES {
        Filed::of(release)?.write(dir, release.name)?;
    }
    Filed::of(&TERMS)?
        .with_other_terms()?
        .write(dir, TERMS.name)?;
    let mut late = vec![(SLOTS[0].to_owned(), "US-CA", ",suppressed".to_owned())];
    late.extend(LATE.rows());
    filed(LATE.name, LATE.basis, LATE.at, &late)?.write(dir, LATE.name)?;
    let dense: Vec<_> = (0..DENSE)
        .map(|n| (format!("period-{n:03}"), "US-TX", observed(DENSE_FROM + n)))
        .collect();
    filed("dense", RESIDENCE, 100, &dense)?.write(dir, "dense")?;

    let main = main_plan();
    let mut plans = BTreeMap::from([
        ("main", main.clone()),
        ("empty", String::new()),
        ("dense", captured("dense", 101, 0)),
        // One record later, in a cell none of the reads is about.
        ("case-later", format!("{main}{}", case(900, 0))),
        // Its clock may be a second off: at worst the reading second itself, then a microsecond more.
        (
            "case-at",
            format!("{main}{}", case(OBSERVED - 1, 1_000_000)),
        ),
        (
            "case-ahead",
            format!("{main}{}", case(OBSERVED - 1, 1_000_001)),
        ),
        (
            "terms",
            format!("{main}{}", captured(TERMS.name, TERMS.at + 1, 0)),
        ),
        (
            "suppressed",
            format!("{main}{}", captured(LATE.name, LATE.at + 1, 0)),
        ),
        // The same history again, for another tenant and in another world.
        (
            "other-tenant",
            format!("partition\t{WORLD}\t{OTHER_TENANT}\n{main}"),
        ),
        (
            "other-world",
            format!("partition\t{OTHER_WORLD}\t{TENANT}\n{main}"),
        ),
    ]);
    for (store, off) in EDGES {
        let plan = [
            captured("res-1", 101, 0),
            captured("occ-1", 151, 0),
            captured("res-2", CUT - 1, 1_000_000 + off),
        ];
        plans.insert(store, plan.concat());
    }
    for (store, plan) in &plans {
        write(&dir.join(store).join("plan.tsv"), plan.as_bytes())?;
    }
    write_archive(dir)?;

    let out = Command::new(crate::m0_reads::lab_binary(repo_root)?)
        .env_clear()
        .arg("--linked-reads-seed")
        .arg(dir)
        .output()
        .map_err(err)?;
    ensure(out.status.success(), || {
        format!("fdcare-lab: {}", String::from_utf8_lossy(&out.stderr))
    })?;
    write(&dir.with_extension("digest"), tree_digest(dir)?.as_bytes())?;
    Ok(done(
        "seed",
        &format!(
            "\"provenance\":\"Sim\",\"world\":\"{WORLD}\",\"stores\":{},\"captures\":{},\"forecasts\":{}",
            plans.len(),
            RELEASES.len(),
            FORECASTS.len()
        ),
    ))
}

/// The six releases once more as a configured archive, which `fdcare` reads instead of the Tape.
fn write_archive(dir: &Path) -> Result<(), String> {
    let home = dir.join("archive");
    let mut archive = DemandArchive::new();
    let mut pins = Vec::new();
    for release in &RELEASES {
        let capture = Filed::of(release)?;
        let manifest = capture.manifest.to_canonical_bytes().map_err(err)?;
        let pin = Digest32::blake3(&manifest);
        archive
            .import_aggregate(pin, &manifest, &capture.content, &capture.terms)
            .map_err(err)?;
        write(&home.join(format!("manifests/{pin}.jsonl")), &manifest)?;
        for bytes in [&capture.content, &capture.terms] {
            let object = Digest32::blake3(bytes).to_hex();
            write(&home.join("objects").join(object), bytes)?;
        }
        pins.push(format!("\"{pin}\""));
    }
    let other = Digest32::blake3(b"an archive nobody filed");
    for (name, digest) in [
        ("archive", archive.replay_digest()),
        ("archive-other", other),
    ] {
        let config = format!(
            "schema = \"fdcare.demand-read/1\"\nworld = \"{WORLD}\"\ningest_root = \"{}\"\narchive_digest = \"{digest}\"\nmanifests = [{}]\n",
            home.display(),
            pins.join(",")
        );
        write(&dir.join(format!("{name}.toml")), config.as_bytes())?;
    }
    Ok(())
}

/// One line per phase that held: what it compared.
fn done(phase: &str, facts: &str) -> Output {
    let line = format!("{{\"ok\":true,\"phase\":\"{phase}\",{facts}}}\n");
    (0, line, String::new())
}

struct Answer {
    exit: i32,
    raw: String,
    envelope: Envelope,
}

impl Answer {
    fn verb(&self) -> &str {
        self.envelope.verb()
    }

    fn part(&self, name: &str) -> Result<&JsonObject, String> {
        let data = self.envelope.data();
        data.get(name)
            .and_then(Field::as_object)
            .ok_or_else(|| format!("`{}` answers no {name}: {}", self.verb(), self.raw))
    }

    fn list(&self, part: Option<&str>, name: &str) -> Result<Vec<&JsonObject>, String> {
        let object = match part {
            Some(part) => self.part(part)?,
            None => self.envelope.data(),
        };
        object
            .get(name)
            .and_then(Field::as_array)
            .ok_or_else(|| format!("`{}` lists no {name}: {}", self.verb(), self.raw))?
            .iter()
            .map(|row| {
                row.as_object()
                    .ok_or_else(|| format!("a row of {name} is no object"))
            })
            .collect()
    }

    fn cursor(&self) -> Option<&str> {
        self.envelope.page()?.list.as_ref()?.next_cursor.as_deref()
    }

    /// The command the answer prints for `verb`.
    fn command(&self, verb: &str) -> Result<Vec<String>, String> {
        let actions = self.envelope.next_actions();
        let command = &actions
            .iter()
            .find(|action| action.command.verb == verb)
            .ok_or_else(|| format!("`{}` offers no `{verb}`", self.verb()))?
            .command;
        ensure(command.program == "fdcare", || {
            format!("`{verb}` is not a command of fdcare")
        })?;
        Ok(verb
            .split_whitespace()
            .map(str::to_owned)
            .chain(command.argv.iter().cloned())
            .collect())
    }

    /// The exact number of the claim a row points to.
    fn count(&self, id: &str) -> Result<u64, String> {
        let claims = self.envelope.claims();
        let claim = claims
            .iter()
            .find(|claim| claim.id == id)
            .ok_or("a row points to a claim that is not in its envelope")?;
        match &claim.repr {
            EnvelopeClaimRepr::Interval {
                lo: Some(lo),
                hi: Some(hi),
                ..
            } if lo == hi && *lo >= 0.0 && lo.fract() == 0.0 => Ok(*lo as u64),
            _ => Err("a claim is not one exact number".into()),
        }
    }
}

fn text<'a>(row: &'a JsonObject, name: &str) -> Result<&'a str, String> {
    row.get(name)
        .and_then(Field::as_str)
        .ok_or_else(|| format!("a row has no {name}"))
}

fn inner<'a>(row: &'a JsonObject, name: &str) -> Result<&'a JsonObject, String> {
    row.get(name)
        .and_then(Field::as_object)
        .ok_or_else(|| format!("a row has no {name}"))
}

fn forecast_id(row: &JsonObject) -> Result<String, String> {
    text(row, "forecast_id").map(str::to_owned)
}

/// Every row's canonical bytes by digest: the page size may move a row, not change it.
fn digests(rows: &[&JsonObject]) -> Vec<String> {
    rows.iter()
        .map(|row| Field::Object((*row).clone()).to_canonical_json())
        .map(|row| Digest32::blake3(row.as_bytes()).to_hex())
        .collect()
}

struct Reader<'a> {
    root: &'a Path,
    dir: PathBuf,
    binary: PathBuf,
}

impl Reader<'_> {
    fn ask(
        &self,
        store: &str,
        argv: &[impl AsRef<str>],
        at: i64,
        changed: &[(&str, &str)],
    ) -> Result<Answer, String> {
        let argv: Vec<&str> = argv.iter().map(AsRef::as_ref).collect();
        let out = Command::new(&self.binary)
            .env_clear()
            .current_dir(self.root)
            .args(&argv)
            .args((!argv.contains(&"--json")).then_some("--json"))
            .env("FDCARE_WORLD", WORLD)
            .env("FDCARE_WORLD_CATALOG", self.dir.join("worlds.toml"))
            .env("FDCARE_STORE_ROOT", self.dir.join(store).join("ledger"))
            .env("FDCARE_STORE_KEYS", self.dir.join("keys.toml"))
            .env("FDCARE_TENANT", TENANT)
            .env("FDCARE_TRACE_LOG", self.trace())
            .envs([crate::e2e::run::TRACE_KEY])
            .env("SOURCE_DATE_EPOCH", at.to_string())
            .envs(changed.iter().copied())
            .output()
            .map_err(err)?;
        let raw = String::from_utf8(out.stdout).map_err(err)?;
        let named = || format!("`fdcare {}` on {store}", argv.join(" "));
        ensure(raw.trim_end().len() <= 32 * 1024, || {
            format!("{} answers more than an envelope holds", named())
        })?;
        let verify = VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        };
        let envelope = Envelope::decode_and_verify(raw.trim(), &verify)
            .map_err(|e| format!("{}: {e}: {raw}", named()))?;
        Ok(Answer {
            exit: out.status.code().unwrap_or(5),
            raw,
            envelope,
        })
    }

    /// Beside the stores, so that a traced read leaves them as they were.
    fn trace(&self) -> PathBuf {
        self.root.join(TRACE_LOG)
    }

    /// A read that must leave with `exit`.
    fn read(
        &self,
        store: &str,
        argv: &[impl AsRef<str>],
        at: i64,
        exit: i32,
    ) -> Result<Answer, String> {
        let answer = self.ask(store, argv, at, &[])?;
        ensure(answer.exit == exit, || {
            let argv: Vec<&str> = argv.iter().map(AsRef::as_ref).collect();
            format!(
                "`fdcare {}` on {store} leaves with {}, not {exit}: {}",
                argv.join(" "),
                answer.exit,
                answer.raw
            )
        })?;
        Ok(answer)
    }

    /// The command `from` prints for `verb`, run as printed. A link to a revision or to rights
    /// carries no clock, because terms and protection are checked again whenever it is read. It is
    /// read here at the observation, and must answer for that second on the same ledger.
    fn follow(&self, from: &Answer, verb: &str, exit: i32) -> Result<Answer, String> {
        let answer = self.read("main", &from.command(verb)?, OBSERVED, exit)?;
        same_cut(from, &answer)?;
        Ok(answer)
    }

    /// `first` and every page its continuations lead to.
    fn pages(&self, store: &str, first: Answer) -> Result<Vec<Answer>, String> {
        let verb = first.verb().to_owned();
        let mut pages = vec![first];
        while let Some(cursor) = pages.last().and_then(Answer::cursor).map(str::to_owned) {
            ensure(pages.len() < 100, || format!("`{verb}` never ends"))?;
            let last = &pages[pages.len() - 1];
            let next = last.command(&verb)?;
            ensure(next.contains(&cursor), || {
                format!("`{verb}` prints a continuation without its cursor")
            })?;
            let page = self.read(store, &next, LATER, last.exit)?;
            pages.push(page);
        }
        Ok(pages)
    }

    /// `argv`, first asked at `at`, read whole at each page size: the identities are `expected`, in
    /// order, every time, and each row is the same bytes whatever page it stands on.
    fn listed(
        &self,
        argv: &[String],
        at: i64,
        (part, rows): (Option<&str>, &str),
        expected: &[String],
        identity: impl Fn(&JsonObject) -> Result<String, String>,
    ) -> Result<Answer, String> {
        let mut whole: Option<Vec<String>> = None;
        let mut last = None;
        for limit in LIMITS {
            let mut argv = argv.to_vec();
            match argv.iter().position(|arg| arg == "--limit") {
                Some(at) => argv[at + 1] = limit.to_owned(),
                None => argv.extend(["--limit".to_owned(), limit.to_owned()]),
            }
            let first = self.read("main", &argv, at, 0)?;
            let what = format!("`{}` at {limit} a page", first.verb());
            let mut pages = self.pages("main", first)?;
            let (mut seen, mut digest) = (Vec::new(), Vec::new());
            for page in &pages {
                same_ledger(&pages[0], page)?;
                let rows = page.list(part, rows)?;
                digest.extend(digests(&rows));
                for row in rows {
                    seen.push(identity(row)?);
                }
            }
            same_rows(&what, expected, &seen)?;
            same_rows(&what, whole.get_or_insert_with(|| digest.clone()), &digest)?;
            last = Some(pages.swap_remove(0));
        }
        last.ok_or_else(|| "no page size was read".into())
    }
}

/// Two answers rest on the same ledger heads.
fn same_ledger(a: &Answer, b: &Answer) -> Result<(), String> {
    ensure(
        a.envelope.anchor().heads == b.envelope.anchor().heads,
        || format!("`{}` and `{}` read different ledgers", a.verb(), b.verb()),
    )
}

/// And they answer for the same second, whenever they were asked.
fn same_cut(a: &Answer, b: &Answer) -> Result<(), String> {
    same_ledger(a, b)?;
    let (one, other) = (&a.envelope.anchor().as_of, &b.envelope.anchor().as_of);
    ensure(one == other, || {
        let (a, b) = (a.verb(), b.verb());
        format!("`{a}` answers for {one:?} and `{b}` for {other:?}")
    })
}

fn at_observation(answer: &Answer) -> Result<(), String> {
    let want = format_dc_instant_rfc3339(DcInstant::from_secs(OBSERVED).map_err(err)?);
    let got = answer.envelope.anchor().as_of.as_deref();
    ensure(got == Some(want.as_str()), || {
        format!("`{}` answers for {got:?}, not {want}", answer.verb())
    })
}

fn basis_of(lane: &str) -> Result<DemandSource, String> {
    BASES
        .into_iter()
        .map(|(basis, _)| basis)
        .find(|basis| basis.lane() == lane)
        .ok_or_else(|| format!("a read shows the lane {lane}"))
}

/// The rights a printed link opens are those of the capture it was printed beside, which says of
/// itself whether a later one has replaced it.
fn rights_of(reader: &Reader, from: &Answer, entry: &str) -> Result<(), String> {
    let mut newest = Vec::new();
    for (basis, _) in BASES {
        newest.extend(entries(Some(basis))?.pop());
    }
    let (exit, want) = if newest.iter().any(|id| id == entry) {
        (0, "WithinAvailabilityBound")
    } else {
        (4, "HistoricalOrStale")
    };
    let rights = reader.follow(from, "data rights show", exit)?;
    let sources = rights.part("sources")?;
    let (seen, state) = (
        text(sources, "artifact")?,
        text(sources, "freshness_state")?,
    );
    ensure(seen == entry && state == want, || {
        format!("the rights are those of {seen}, {state}, not of {entry}, {want}")
    })
}

/// Source status, page by page, to each basis's history, its last revision and its rights.
fn histories(reader: &Reader) -> Result<Output, String> {
    let status = ["data", "status", "--source", WONDER, "--limit", "1"];
    let first = reader.read("main", &status, OBSERVED, 0)?;
    let pages = reader.pages("main", first)?;
    let mut lanes = Vec::new();
    let mut compared = 0;
    for page in &pages {
        at_observation(page)?;
        same_cut(&pages[0], page)?;
        let [row] = page.list(Some("sources"), "lanes")?[..] else {
            return Err("a page of one row does not hold one".into());
        };
        let lane = text(row, "lane")?;
        lanes.push(lane.to_owned());
        let basis = basis_of(lane)?;
        let ids = entries(Some(basis))?;
        let newest = ids.last().ok_or("a basis has no release")?;
        ensure(text(row, "latest_artifact")? == newest.as_str(), || {
            format!("status names another latest capture of {lane}")
        })?;

        let argv = page.command("demand vintage list")?;
        let list = reader.listed(&argv, LATER, (Some("demand"), "rows"), &ids, |row| {
            let capture = inner(row, "capture")?;
            ensure(text(capture, "lane")? == lane, || {
                "the history mixes two bases".into()
            })?;
            Ok(text(capture, "entry_id")?.to_owned())
        })?;
        same_cut(page, &list)?;
        let revision = reader.follow(&list, "demand revisions", 0)?;
        let of: Vec<&Release> = RELEASES.iter().filter(|r| r.basis == basis).collect();
        compared += revised(&revision, of[of.len() - 2], of[of.len() - 1])?;
        rights_of(reader, &list, newest)?;
        rights_of(reader, page, newest)?;

        // The earlier neighbours, from the identities the history showed.
        for (pair, ids) in of.windows(2).zip(ids.windows(2)).rev().skip(1) {
            let argv = ["demand", "revisions", "--from", &ids[0], "--to", &ids[1]];
            compared += revised(&reader.read("main", &argv, OBSERVED, 0)?, pair[0], pair[1])?;
        }
    }
    let expected = BASES.map(|(basis, _)| basis.lane().to_owned());
    same_rows("`data status`", &expected, &lanes)?;
    Ok(done(
        "histories",
        &format!(
            "\"status_pages\":{},\"histories\":{},\"captures\":{},\"revised_cells\":{compared}",
            pages.len(),
            lanes.len(),
            RELEASES.len()
        ),
    ))
}

/// Each cell's two counts, and the smallest additions and removals that explain the change.
fn revised(answer: &Answer, from: &Release, to: &Release) -> Result<usize, String> {
    let demand = answer.part("demand")?;
    for (side, release) in [("from", from), ("to", to)] {
        let want = Filed::of(release)?.entry_id()?;
        ensure(text(inner(demand, side)?, "entry_id")? == want, || {
            format!("the comparison's `{side}` is not {}", release.name)
        })?;
    }
    let mut expected = Vec::new();
    for (slot, (before, after)) in SLOTS.iter().zip(from.counts.iter().zip(to.counts)) {
        let (added, removed) = (after.saturating_sub(*before), before.saturating_sub(after));
        expected.push(format!("{slot}: {before} to {after}, +{added} -{removed}"));
    }
    let mut seen = Vec::new();
    for row in answer.list(Some("demand"), "rows")? {
        let refs = inner(row, "claim_refs")?;
        let count = |name: &str| answer.count(text(refs, name)?);
        seen.push(format!(
            "{}: {} to {}, +{} -{}",
            text(inner(row, "selector")?, "slot")?,
            count("before")?,
            count("after")?,
            count("added")?,
            count("removed")?
        ));
    }
    same_rows("`demand revisions`", &expected, &seen)?;
    Ok(seen.len())
}

/// Tape status to every capture in ledger order, and to the rights of the first one shown.
fn captures(reader: &Reader) -> Result<Output, String> {
    let argv = ["tape", "status", "--source", WONDER];
    let status = reader.read("main", &argv, OBSERVED, 0)?;
    at_observation(&status)?;
    // Without a source the same rows stand among those of sources nobody has captured here.
    let every = reader.read("main", &["tape", "status"], OBSERVED, 4)?;
    same_cut(&status, &every)?;
    let (captured, others): (Vec<_>, Vec<_>) = every
        .list(None, "lanes")?
        .into_iter()
        .partition(|row| text(row, "capture_count") != Ok("0"));
    let alone = digests(&status.list(None, "lanes")?);
    same_rows("`tape status`", &alone, &digests(&captured))?;
    ensure(!alone.is_empty() && !others.is_empty(), || {
        "`tape status` shows one source however it is asked".into()
    })?;
    let ids = entries(None)?;
    // `tape show` counts by ledger sequence, so its clock is the caller's.
    let argv = status.command("tape show")?;
    let shown = reader.listed(&argv, OBSERVED, (None, "captures"), &ids, |row| {
        Ok(text(row, "entry_id")?.to_owned())
    })?;
    same_cut(&status, &shown)?;
    rights_of(reader, &shown, &ids[0])?;
    Ok(done("captures", &format!("\"captures\":{}", ids.len())))
}

/// The registered identities, by the names of [`FORECASTS`].
fn registered(reader: &Reader) -> Result<BTreeMap<String, String>, String> {
    fs::read_to_string(reader.dir.join("main/forecasts.tsv"))
        .map_err(err)?
        .lines()
        .map(|line| {
            let (name, id) = line.split_once('\t').ok_or("a forecast has no identity")?;
            Ok((name.to_owned(), id.to_owned()))
        })
        .collect()
}

/// Forecast lanes to the due queue and the history of each, then to the scores.
fn forecasts(reader: &Reader) -> Result<Output, String> {
    let ids = registered(reader)?;
    // Registered order, of one basis or of both.
    let of = |basis: Option<DemandSource>, keep: &dyn Fn(&str, i64) -> bool| -> Vec<String> {
        FORECASTS
            .iter()
            .filter(|(name, lane, _, cutoff)| {
                basis.is_none_or(|basis| *lane == basis) && keep(name, *cutoff)
            })
            .map(|(name, ..)| ids[*name].clone())
            .collect()
    };
    let every = |_: &str, _: i64| true;
    let open = |name: &str, _: i64| name != "settled";
    let due = |name: &str, cutoff: i64| name != "settled" && cutoff <= OBSERVED;

    let argv = ["forecast", "lanes", "--limit", "1"];
    let first = reader.read("main", &argv, OBSERVED, 0)?;
    let pages = reader.pages("main", first)?;
    // Lanes are sorted by a digest of their names, so they are looked up here, not counted off.
    let (mut lanes, mut scored) = (BTreeSet::new(), Vec::new());
    for page in &pages {
        at_observation(page)?;
        same_cut(&pages[0], page)?;
        let [row] = page.list(None, "lanes")?[..] else {
            return Err("a page of one lane does not hold one".into());
        };
        let lane = text(row, "lane")?;
        ensure(lanes.insert(lane.to_owned()), || {
            format!("{lane} is listed twice")
        })?;
        let basis = Some(basis_of(lane)?);
        let (all, queue) = (of(basis, &every), of(basis, &due));
        for (name, want) in [
            ("registration_count", Some(all.len().to_string())),
            ("unresolved_count", Some(of(basis, &open).len().to_string())),
            ("due_count", Some(queue.len().to_string())),
            ("latest_entry", entries(basis)?.pop()),
        ] {
            let got = text(row, name)?;
            ensure(want.as_deref() == Some(got), || {
                format!("{lane} has {name} {got}, not {want:?}")
            })?;
        }
        for (verb, expected) in [("forecast ledger", all), ("forecast due", queue)] {
            let argv = page.command(verb)?;
            let rows = (None, "registrations");
            let list = reader.listed(&argv, LATER, rows, &expected, forecast_id)?;
            same_cut(page, &list)?;
            for row in list.list(None, "registrations")? {
                if text(row, "score_status")? == "scored" {
                    scored.push(forecast_id(row)?);
                }
            }
        }
    }
    ensure(lanes.len() == BASES.len(), || {
        format!("{} forecast lanes, not {}", lanes.len(), BASES.len())
    })?;

    let [settled] = &scored[..] else {
        return Err(format!("{} forecasts are listed as scored", scored.len()));
    };
    ensure(ids.get("settled") == Some(settled), || {
        "the forecast listed as scored is not the settled one".into()
    })?;
    let score = reader.read("main", &["forecast", "score", settled], OBSERVED, 0)?;
    let [loss] = score.envelope.claims() else {
        return Err("a score is one claim".into());
    };
    // The forecast gave six chances in ten to a month below the cutpoint. -ln 0.6 is what the first
    // month costs; the second month, or the categories the other way round, would cost -ln 0.4.
    let loss = score.count(&loss.id)?;
    ensure(loss == LOSS_PPM, || format!("a loss of {loss} ppm"))?;
    rights_of(reader, &score, &entries(None)?[0])?;
    let pending = of(None, &open);
    for id in &pending {
        let answer = reader.read("main", &["forecast", "score", id], OBSERVED, 4)?;
        let state = text(answer.envelope.data(), "score_status")?;
        ensure(
            state == "pending" && answer.envelope.claims().is_empty(),
            || format!("an open forecast is {state}"),
        )?;
    }
    Ok(done(
        "forecasts",
        &format!(
            "\"lanes\":{},\"registrations\":{},\"due\":{},\"pending\":{},\"loss_ppm\":{loss}",
            lanes.len(),
            FORECASTS.len(),
            of(None, &due).len(),
            pending.len()
        ),
    ))
}

fn show(cut: i64, basis: &str) -> Vec<String> {
    let cut = cut.to_string();
    [
        "demand", "show", "--geo", "US-TX", "--basis", basis, "--as-of", &cut,
    ]
    .map(str::to_owned)
    .to_vec()
}

/// The counts of a `demand show`, slot by slot.
fn shown(answer: &Answer) -> Result<Vec<String>, String> {
    answer
        .list(Some("demand"), "rows")?
        .iter()
        .map(|row| {
            let slot = text(inner(row, "support")?, "slot")?;
            let count = answer.count(text(row, "claim_ref")?)?;
            Ok(format!("{slot}: {count}"))
        })
        .collect()
}

fn counted(release: &Release) -> Vec<String> {
    SLOTS
        .iter()
        .zip(release.counts)
        .map(|(slot, count)| format!("{slot}: {count}"))
        .collect()
}

/// Every cut a release could change: its own second, when it is not yet recorded, and the next.
fn counts(reader: &Reader) -> Result<Output, String> {
    let mut cuts = 0;
    for (basis, name) in BASES {
        for step in RELEASES {
            for cut in [step.at, step.at + 1] {
                let newest = RELEASES
                    .iter()
                    .rfind(|release| release.basis == basis && release.at < cut);
                let exit = if newest.is_some() { 0 } else { 4 };
                let answer = reader.read("main", &show(cut, name), OBSERVED, exit)?;
                let state = text(answer.part("demand")?, "selection_state")?;
                let want = newest.map(counted).unwrap_or_default();
                same_rows(&format!("{name} as of {cut}"), &want, &shown(&answer)?)?;
                ensure(newest.is_some() || state == "Missing", || {
                    format!("{name} as of {cut} is {state} before any release")
                })?;
                cuts += 1;
            }
        }
    }
    Ok(done("counts", &format!("\"cuts\":{cuts}")))
}

/// Reads that must see the whole ledger behind the clock they are asked at, and how each refuses.
const EARLY: [(&[&str], u16); 3] = [
    (&["data", "status", "--source", WONDER], 108),
    (&["demand", "vintage", "list"], 108),
    (&["tape", "status", "--source", WONDER], 248),
];

/// A capture whose clock may be up to a second off counts from the last microsecond it can mean.
fn availability(reader: &Reader) -> Result<Output, String> {
    let mut facts = Vec::new();
    for (store, off) in EDGES {
        let selected = RELEASES[if off > 0 { 0 } else { 2 }];
        let answer = reader.read(store, &show(CUT, "Residence"), OBSERVED, 0)?;
        same_rows(store, &counted(&selected), &shown(&answer)?)?;
        if off <= 0 {
            let capture = inner(answer.part("demand")?, "selected_capture")?;
            let upper = text(capture, "committed_available_upper_micros")?;
            let want = (CUT * 1_000_000 + off).to_string();
            ensure(upper == want, || format!("{store} is available at {upper}"))?;
        }
        // Read at that second itself, the store is either whole or not there yet.
        for (argv, code) in EARLY {
            if off <= 0 {
                reader.read(store, argv, CUT, 0)?;
            } else {
                withheld(&reader.ask(store, argv, CUT, &[])?, store, code)?;
            }
        }
        facts.push(format!("\"{store}\":\"{}\"", selected.name));
    }
    Ok(done("availability", &facts.join(",")))
}

/// A refusal with the right code that shows nothing it refused to read.
fn withheld(answer: &Answer, what: &str, code: u16) -> Result<(), String> {
    let envelope = &answer.envelope;
    let got = envelope.refusal().map(|refusal| refusal.code.as_u16());
    ensure(got == Some(code), || {
        format!(
            "{what}: `{}` leaves with {} and {got:?}, not {code}",
            answer.verb(),
            answer.exit
        )
    })?;
    let data = envelope.data();
    let empty = ["demand", "sources", "registrations", "captures", "lanes"]
        .iter()
        .all(|part| data.get(part).is_none());
    ensure(
        empty && envelope.claims().is_empty() && envelope.page().is_none(),
        || format!("{what}: `{}` refuses and still answers", answer.verb()),
    )
}

/// A record in a cell no read is about still bounds when all of them may be read.
fn clocks(reader: &Reader) -> Result<Output, String> {
    let forecast: (&[&str], u16) = (&["forecast", "ledger"], 248);
    let mut refused = 0;
    for (argv, code) in EARLY.into_iter().chain([forecast]) {
        reader.read("case-at", argv, OBSERVED, 0)?;
        let early = reader.ask("case-ahead", argv, OBSERVED, &[])?;
        withheld(&early, "a microsecond early", code)?;
        reader.read("case-ahead", argv, OBSERVED + 1, 0)?;
        refused += 1;
    }
    Ok(done(
        "clocks",
        &format!("\"reads_refused_early\":{refused}"),
    ))
}

/// More rows than one envelope holds, each complete, none lost at a page break.
fn dense(reader: &Reader) -> Result<Output, String> {
    let argv = [
        "demand",
        "show",
        "--geo",
        "US-TX",
        "--basis",
        "Residence",
        "--limit",
        "1000",
    ];
    let first = reader.read("dense", &argv, OBSERVED, 0)?;
    let pages = reader.pages("dense", first)?;
    let mut seen = Vec::new();
    for page in &pages {
        same_ledger(&pages[0], page)?;
        seen.extend(shown(page)?);
    }
    let want: Vec<_> = (0..DENSE)
        .map(|n| format!("period-{n:03}: {}", DENSE_FROM + n))
        .collect();
    same_rows("`demand show` of a dense release", &want, &seen)?;
    ensure(pages.len() > 1, || "one page held every row".into())?;
    Ok(done(
        "dense",
        &format!("\"rows\":{},\"pages\":{}", seen.len(), pages.len()),
    ))
}

/// Continuations saved from the main store, each carried into a place it does not belong.
fn saved(reader: &Reader) -> Result<Output, String> {
    let archive = reader.dir.join("archive.toml").display().to_string();
    let mut outcomes = Vec::new();
    let mut wrong = Vec::new();
    let starts: [&[&str]; 4] = [
        &["data", "status", "--source", WONDER],
        &["demand", "vintage", "list", "--source", RESIDENCE.lane()],
        &["forecast", "ledger"],
        &["forecast", "lanes"],
    ];
    for start in starts {
        let first = [start, &["--limit", "1"]].concat();
        let page = reader.read("main", &first, OBSERVED, 0)?;
        let argv = page.command(page.verb())?;
        // The same command, unchanged, still answers.
        let answer = reader.read("main", &argv, LATER, 0)?;
        let verb = answer.verb();
        let at = argv
            .iter()
            .position(|arg| arg == "--cursor")
            .ok_or("a continuation has no cursor")?
            + 1;
        let mut moved = argv.clone();
        moved[at] = shifted(&argv[at])?;
        let mut elsewhere = argv.clone();
        for arg in elsewhere.iter_mut().filter(|arg| *arg == WORLD) {
            *arg = OTHER_WORLD.to_owned();
        }
        let mut refused = |case: &str,
                           store: &str,
                           argv: &[String],
                           at: i64,
                           changed: &[(&str, &str)],
                           code: u16|
         -> Result<(), String> {
            let answer = reader.ask(store, argv, at, changed)?;
            let got = answer.envelope.refusal().map_or(0, |r| r.code.as_u16());
            outcomes.push(format!("\"{verb}, {case}\":{got}"));
            wrong.extend(withheld(&answer, case, code).err());
            Ok(())
        };
        refused("shifted", "main", &moved, LATER, &[], 346)?;
        refused("earlier clock", "main", &argv, OBSERVED - 1, &[], 346)?;
        refused("later ledger", "case-later", &argv, LATER, &[], 346)?;
        for (store, argv, changed) in [
            ("other-tenant", &argv, ("FDCARE_TENANT", OTHER_TENANT)),
            ("other-world", &elsewhere, ("FDCARE_WORLD", OTHER_WORLD)),
        ] {
            // The history there answers, and has the same heads: only the partition differs.
            let own = reader.ask(store, &first, OBSERVED, &[changed])?;
            ensure(own.exit == 0, || format!("{store}: {}", own.raw))?;
            same_ledger(&page, &own)?;
            refused(store, store, argv, LATER, &[changed], 346)?;
        }
        // The largest page a read supports answers. One row more is refused as a usage error
        // before anything is read, not answered with a smaller page.
        let sized = |limit: &str| -> Vec<String> {
            start
                .iter()
                .copied()
                .chain(["--limit", limit])
                .map(str::to_owned)
                .collect()
        };
        reader.read("main", &sized("1000"), OBSERVED, 0)?;
        refused("over budget", "main", &sized("1001"), OBSERVED, &[], 346)?;
        // A continuation carried into another filter is refused, and the same filter without the
        // cursor answers: the refusal is the cursor's, not the filter's.
        if let Some((flag, other)) = refilter(verb) {
            let mut refiltered = argv.clone();
            let value = refiltered
                .iter()
                .position(|arg| arg == flag)
                .ok_or_else(|| format!("`{verb}` continues without its {flag}"))?
                + 1;
            refiltered[value] = other.to_owned();
            refused("changed filter", "main", &refiltered, LATER, &[], 346)?;
            let mut fresh = refiltered;
            fresh.drain(at - 1..=at);
            let own = reader.ask("main", &fresh, LATER, &[])?;
            ensure(own.envelope.refusal().is_none(), || {
                format!("`{verb}` refuses the other filter itself: {}", own.raw)
            })?;
        }
        if verb == "demand vintage list" {
            let config = [("FDCARE_DEMAND_CONFIG", archive.as_str())];
            refused("tape to archive", "main", &argv, LATER, &config, 346)?;
            let own = reader.ask("main", &first, OBSERVED, &config)?;
            let argv = own.command(own.verb())?;
            refused("archive to tape", "main", &argv, LATER, &[], 346)?;
        }
    }
    ensure(wrong.is_empty(), || wrong.join("; "))?;
    Ok(done(
        "saved",
        &format!(
            "\"cases\":{},\"codes\":{{{}}}",
            outcomes.len(),
            outcomes.join(",")
        ),
    ))
}

/// Another value of the filter a continuation carries, for the saved reads that carry one. Each is
/// a value the read accepts on its own, so a refusal can only come from the cursor.
fn refilter(verb: &str) -> Option<(&'static str, &'static str)> {
    match verb {
        "data status" => Some(("--source", "statcan-13-10-0768")),
        "demand vintage list" => Some(("--source", OCCURRENCE.lane())),
        _ => None,
    }
}

/// The same cursor one row back, still inside the list.
fn shifted(cursor: &str) -> Result<String, String> {
    let mut fields: Vec<String> = cursor.split(':').map(str::to_owned).collect();
    // `fc1` cursors end in a digest, the others in the position.
    let back = if fields[0] == "fc1" { 2 } else { 1 };
    let at = fields.len().checked_sub(back).ok_or("no position")?;
    let position: u64 = fields[at].parse().map_err(|_| "a cursor has no position")?;
    fields[at] = position.checked_sub(1).ok_or("a first page")?.to_string();
    Ok(fields.join(":"))
}

/// A source that is too old or was never captured says so with exit 4, not with a number or a zero.
fn stale(reader: &Reader) -> Result<Output, String> {
    let status = ["data", "status", "--source", WONDER];
    let aged = OBSERVED + 46 * 86_400;
    for (store, at, want) in [("main", aged, "Stale"), ("empty", OBSERVED, "Missing")] {
        let answer = reader.read(store, &status, at, 4)?;
        let rows = answer.list(Some("sources"), "lanes")?;
        of_each_basis(store, &rows, "freshness_state", [want; 2])?;
        let vouched = answer
            .envelope
            .claims()
            .iter()
            .any(|claim| !matches!(claim.repr, EnvelopeClaimRepr::StateOnly { .. }));
        ensure(!vouched, || {
            format!("{store} states a value for a source it cannot vouch for")
        })?;
        let lanes = reader.read(store, &["demand", "lanes"], at, 4)?;
        let rows = lanes.list(Some("demand"), "rows")?;
        of_each_basis(store, &rows, "state", [want; 2])?;
        silent(&lanes, &RELEASES)?;
    }
    // The same forecast that scored inside the bound has no fresh evidence outside it.
    let ids = registered(reader)?;
    let settled = ids.get("settled").ok_or("nothing was resolved")?;
    let late = reader.ask("main", &["forecast", "score", settled], aged, &[])?;
    withheld(&late, "a score on an aged source", 234)?;
    Ok(done("stale", "\"late_score\":234"))
}

/// A revision that takes deaths away, read a second before its release stops being current and again
/// when it does. The rows are the same; only the second answer says that they are old.
fn boundary(reader: &Reader) -> Result<Output, String> {
    let (from, to) = (RELEASES[0], RELEASES[2]);
    let ids = [Filed::of(&from)?.entry_id()?, Filed::of(&to)?.entry_id()?];
    let argv = ["demand", "revisions", "--from", &ids[0], "--to", &ids[1]];
    let end = to.at + CURRENT_FOR;
    for (at, exit, want) in [(end - 1, 0, "WithinAvailabilityBound"), (end, 4, "Stale")] {
        let answer = reader.read("main", &argv, at, exit)?;
        revised(&answer, &from, &to)?;
        let freshness = text(answer.part("demand")?, "freshness")?;
        ensure(freshness == want, || {
            format!("second {at} is {freshness}, not {want}")
        })?;
    }
    let removed = from.counts[0] - to.counts[0];
    Ok(done("boundary", &format!("\"removed\":{removed}")))
}

/// One row for each basis and no other, with `want` in `field`.
fn of_each_basis(
    what: &str,
    rows: &[&JsonObject],
    field: &str,
    want: [&str; 2],
) -> Result<(), String> {
    let want = BASES.iter().zip(want).map(|((basis, _), want)| {
        let lane = basis.lane();
        format!("{lane}: {want}")
    });
    let seen = rows.iter().map(|row| {
        let value = match row.get(field) {
            Some(Field::Bool(value)) => value.to_string(),
            _ => text(row, field)?.to_owned(),
        };
        Ok(format!("{}: {value}", text(row, "lane")?))
    });
    let seen = seen.collect::<Result<Vec<_>, String>>()?;
    same_rows(
        &format!("{what}, {field}"),
        &want.collect::<Vec<_>>(),
        &seen,
    )
}

/// Every count that any store holds.
fn filed_counts() -> Vec<u64> {
    let releases = RELEASES.iter().chain([&LATE, &TERMS]);
    releases
        .flat_map(|release| release.counts)
        .chain(DENSE_FROM..DENSE_FROM + DENSE)
        .collect()
}

/// The first of `counts`, as printed or as filed, that stands in `raw` as a word.
fn repeated(raw: &str, counts: impl IntoIterator<Item = u64>) -> Option<&str> {
    let counts: BTreeSet<String> = counts
        .into_iter()
        .flat_map(|count| [count.to_string(), format!("{count}000000")])
        .collect();
    raw.split(|c: char| !c.is_ascii_alphanumeric())
        .find(|word| counts.contains(*word))
}

/// A trace line without the size of its answer and the time it took. Those are numbers of their own,
/// and one of them may well equal a count.
fn unmeasured(line: &str) -> String {
    let measure = |part: &&str| part.starts_with("\"bytes\":") || part.starts_with("\"micros\":");
    let parts: Vec<&str> = line.split(',').filter(|part| !measure(part)).collect();
    parts.join(",")
}

fn silent(answer: &Answer, releases: &[Release]) -> Result<(), String> {
    let shows = repeated(&answer.raw, releases.iter().flat_map(|r| r.counts));
    let number = answer
        .envelope
        .claims()
        .iter()
        .any(|claim| matches!(claim.repr, EnvelopeClaimRepr::Interval { .. }));
    ensure(shows.is_none() && !number, || {
        format!("`{}` shows a withheld count {shows:?}", answer.verb())
    })
}

/// Terms that changed on one basis hold both, on every page and under every filter.
fn terms(reader: &Reader) -> Result<Output, String> {
    let (mut held, mut withdrawn) = (0, 0);
    let filters: [&[&str]; 4] = [
        &[],
        &["--source", WONDER],
        &["--domain", "us-mortality-live"],
        &["--domain", "Unknown"],
    ];
    for filter in filters {
        let argv = [&["data", "status", "--limit", "1"][..], filter].concat();
        let first = reader.read("terms", &argv, OBSERVED, 4)?;
        for page in reader.pages("terms", first)? {
            silent(&page, &RELEASES)?;
            for row in page.list(Some("sources"), "lanes")? {
                let lane = text(row, "lane")?;
                if basis_of(lane).is_err() {
                    continue;
                }
                let history = text(row, "terms_history")?;
                ensure(history == "ChangedForSource", || {
                    format!("{lane} says its terms are {history}")
                })?;
                ensure(page.command("why")? == ["why", "260"], || {
                    format!("{lane} does not say why it is held")
                })?;
                // A status limited to a domain never offers a history. The others do on the main
                // store, where `histories` follows the offer.
                if !filter.contains(&"--domain") {
                    ensure(page.command("demand vintage list").is_err(), || {
                        format!("{lane} still offers its history")
                    })?;
                    withdrawn += 1;
                }
                held += 1;
            }
        }
    }
    let list = |basis: DemandSource| {
        ["demand", "vintage", "list", "--source", basis.lane()]
            .map(str::to_owned)
            .to_vec()
    };
    let compare = reader
        .read("main", &list(RESIDENCE), OBSERVED, 0)?
        .command("demand revisions")?;
    let reads = [
        list(RESIDENCE),
        list(OCCURRENCE),
        show(OBSERVED, "Residence"),
        // Before the terms changed.
        show(CUT - 200, "Occurrence"),
        compare,
    ];
    for argv in &reads {
        let answer = reader.ask("terms", argv, OBSERVED, &[])?;
        withheld(&answer, "changed terms", 260)?;
        silent(&answer, &RELEASES)?;
    }
    Ok(done(
        "terms",
        &format!(
            "\"held_rows\":{held},\"withdrawn_offers\":{withdrawn},\"refused_reads\":{}",
            reads.len()
        ),
    ))
}

/// A suppressed cell published later, in another state, withholds every residence count: those of
/// earlier releases, and those that stand beside it.
fn suppressed(reader: &Reader) -> Result<Output, String> {
    let residence: Vec<Release> = RELEASES
        .into_iter()
        .chain([LATE])
        .filter(|release| release.basis == RESIDENCE)
        .collect();
    for cut in [residence[1].at + 1, OBSERVED] {
        let answer = reader.read("suppressed", &show(cut, "Residence"), OBSERVED, 4)?;
        silent(&answer, &residence)?;
        let mut seen = Vec::new();
        for row in answer.list(Some("demand"), "rows")? {
            let slot = text(inner(row, "support")?, "slot")?;
            seen.push(format!("{slot}: {}", text(row, "state")?));
        }
        let want = SLOTS.map(|slot| format!("{slot}: Protected"));
        same_rows(&format!("Residence as of {cut}"), &want, &seen)?;
    }
    let lanes = reader.read("suppressed", &["demand", "lanes"], OBSERVED, 4)?;
    silent(&lanes, &residence)?;
    let rows = lanes.list(Some("demand"), "rows")?;
    let withheld = "numeric_counts_withheld";
    of_each_basis("suppressed", &rows, withheld, ["true", "false"])?;
    let owned = |argv: &[&str]| argv.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
    let list = ["demand", "vintage", "list", "--source", RESIDENCE.lane()];
    let compare = reader
        .read("main", &list, OBSERVED, 0)?
        .command("demand revisions")?;
    let reads = [
        // A comparison saved before it, and a page that ends before it.
        (compare, 4),
        (owned(&[&list[..], &["--limit", "2"]].concat()), 4),
        (owned(&["data", "status", "--source", WONDER]), 0),
        (owned(&["tape", "show", "--source", WONDER]), 0),
    ];
    for (argv, exit) in &reads {
        let answer = reader.read("suppressed", argv, OBSERVED, *exit)?;
        silent(&answer, &residence)?;
    }
    // The other basis is another table, and still answers.
    let other = reader.read("suppressed", &show(OBSERVED, "Occurrence"), OBSERVED, 0)?;
    same_rows("Occurrence", &counted(&RELEASES[4]), &shown(&other)?)?;
    Ok(done(
        "suppressed",
        &format!(
            "\"protected_rows\":4,\"silent_reads\":{},\"other_basis_answers\":true",
            reads.len() + 3
        ),
    ))
}

/// The configured archive lists and counts the same releases from its own pins.
fn archive(reader: &Reader) -> Result<Output, String> {
    let config = reader.dir.join("archive.toml").display().to_string();
    let chosen = [("FDCARE_DEMAND_CONFIG", config.as_str())];
    let ask = |argv: &[String]| -> Result<Answer, String> {
        let answer = reader.ask("main", argv, OBSERVED, &chosen)?;
        ensure(answer.exit == 0, || format!("the archive: {}", answer.raw))?;
        let mode = text(answer.part("demand")?, "source_mode")?;
        ensure(mode == "pinned_archive", || format!("read from {mode}"))?;
        Ok(answer)
    };
    let mut counted_releases = 0;
    for (basis, name) in BASES {
        let of: Vec<Release> = RELEASES.into_iter().filter(|r| r.basis == basis).collect();
        let want = of
            .iter()
            .map(|release| {
                let digest = Filed::of(release)?.manifest.digest().map_err(err)?;
                Ok(format!("{} {digest}", release.name))
            })
            .collect::<Result<Vec<_>, String>>()?;
        for limit in LIMITS {
            let argv = [
                "demand",
                "vintage",
                "list",
                "--source",
                basis.lane(),
                "--limit",
                limit,
            ];
            let mut page = ask(&argv.map(str::to_owned))?;
            let mut seen = Vec::new();
            loop {
                for row in page.list(Some("demand"), "rows")? {
                    let capture = inner(row, "capture")?;
                    let (vintage, pin) = (text(capture, "vintage")?, text(capture, "manifest")?);
                    seen.push(format!("{vintage} {pin}"));
                }
                if page.cursor().is_none() || seen.len() > want.len() {
                    break;
                }
                page = ask(&page.command("demand vintage list")?)?;
            }
            same_rows(&format!("the archive's {name}"), &want, &seen)?;
        }
        for release in &of {
            let answer = ask(&show(release.at + 1, name))?;
            same_rows(release.name, &counted(release), &shown(&answer)?)?;
            counted_releases += 1;
        }
    }
    // A configuration that names no archive, or one nobody filed, refuses. It is no Tape read.
    let other = reader.dir.join("archive-other.toml").display().to_string();
    let mut refused = 0;
    for (config, code) in [("", 346), (other.as_str(), 235)] {
        for argv in [
            show(OBSERVED, "Residence"),
            ["demand", "lanes"].map(str::to_owned).to_vec(),
            ["demand", "vintage", "list"].map(str::to_owned).to_vec(),
        ] {
            let chosen = [("FDCARE_DEMAND_CONFIG", config)];
            let answer = reader.ask("main", &argv, OBSERVED, &chosen)?;
            withheld(&answer, "no such archive", code)?;
            refused += 1;
        }
    }
    Ok(done(
        "archive",
        &format!("\"releases\":{counted_releases},\"refused_archives\":{refused}"),
    ))
}

/// Nobody but the provisioned operator resolves a forecast, due or not.
fn resolver(reader: &Reader) -> Result<Output, String> {
    let ids = registered(reader)?;
    for id in ids.values() {
        let answer = reader.ask("main", &["forecast", "resolve", id], LATER, &[])?;
        withheld(&answer, "an agent resolving", 318)?;
        ensure(answer.exit == 7, || format!("exit {}", answer.exit))?;
    }
    Ok(done("resolver", &format!("\"refused_318\":{}", ids.len())))
}

/// No read wrote to a store, and the trace of all of them holds no count, term or key.
fn unchanged(reader: &Reader) -> Result<Output, String> {
    let before = fs::read_to_string(reader.dir.with_extension("digest")).map_err(err)?;
    let now = tree_digest(&reader.dir)?;
    ensure(before == now, || "a read changed a file".into())?;
    let trace = fs::read_to_string(reader.trace()).map_err(err)?;
    let found = ["Synthetic confirmed", "Revised terms", "wonder.cdc.gov"]
        .map(str::to_owned)
        .into_iter()
        .chain(["91", "42", "92"].map(|byte| byte.repeat(32)))
        .any(|secret| trace.contains(&secret));
    let said: String = trace.lines().map(|line| unmeasured(line) + "\n").collect();
    let count = repeated(&said, filed_counts());
    ensure(!found && count.is_none(), || {
        format!("the trace repeats a term, a key or a count {count:?}")
    })?;
    ensure(!trace.is_empty(), || "no read was traced".into())?;
    Ok(done(
        "unchanged",
        &format!(
            "\"files_unchanged\":true,\"trace_events\":{}",
            trace.lines().count()
        ),
    ))
}

fn run(
    phase: &str,
    root: &Path,
    repo_root: &Path,
    binary: Option<&Path>,
) -> Result<Output, String> {
    let dir = root.join(DIR);
    let read = match phase {
        "seed" => {
            write(&root.join(TRACE_LOG), b"")?;
            return seed(&dir, repo_root);
        }
        "histories" => histories,
        "captures" => captures,
        "forecasts" => forecasts,
        "counts" => counts,
        "availability" => availability,
        "clocks" => clocks,
        "dense" => dense,
        "saved" => saved,
        "stale" => stale,
        "boundary" => boundary,
        "terms" => terms,
        "suppressed" => suppressed,
        "archive" => archive,
        "resolver" => resolver,
        "unchanged" => unchanged,
        _ => return Ok((2, String::new(), USAGE.to_owned())),
    };
    let binary = binary.ok_or("the compiled fdcare binary is required (FDCARE_BIN)")?;
    let reader = Reader {
        root,
        dir,
        binary: crate::m0_reads::validate_fdcare_bin(binary)?,
    };
    // A comparison that fails is the scenario's finding, not a broken fixture.
    Ok(read(&reader).unwrap_or_else(|e| {
        let detail = Field::Str(e.clone()).to_canonical_json();
        let line = format!("{{\"ok\":false,\"phase\":\"{phase}\",\"detail\":{detail}}}\n");
        (8, line, format!("{phase}: {e}\n"))
    }))
}

/// Sandbox entry point used by `xtask e2e m0-linked-reads`.
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> Output {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    world_dir
        .canonicalize()
        .map_err(err)
        .and_then(|root| run(phase, &root, repo_root, fdcare_bin))
        .unwrap_or_else(|e| {
            (
                5,
                String::new(),
                format!("linked-reads fixture failed: {e}\n"),
            )
        })
}

/// CLI entry point for `xtask linked-reads-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> Output {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let world_dir = var("FDCARE_WORLD_DIR")
        .unwrap_or_else(|| repo_root.join("target/test-logs/linked-reads-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (5, String::new(), format!("linked-reads sandbox: {e}\n"));
    }
    execute_in_sandbox(args, &world_dir, repo_root, var("FDCARE_BIN").as_deref())
}

/// `e2e:m0-linked-reads`.
#[must_use]
pub fn e2e_script() -> Script {
    let int = JsonValue::Int;
    let s = |value: &str| JsonValue::str(value);
    let phase = |name: &str, facts: &[(&str, JsonValue)]| {
        let expect = [("/ok", JsonValue::Bool(true))]
            .iter()
            .chain(facts)
            .try_fold(Expect::ok(), |expect, (path, value)| {
                expect.with_json_path(path, value.clone())
            })
            .expect("linked-reads expectation");
        let argv = ["xtask", "linked-reads-fixture", name].map(str::to_owned);
        Step::new(name, argv.to_vec(), expect)
    };
    Script {
        name: "m0-linked-reads".to_owned(),
        description: "Source status, histories, revisions, rights, captures and due forecasts, reached by following the printed commands from one authenticated observation, and the score of the forecast listed as scored, compared row by row with the literal tables behind it; then the same continuations after a shifted position, another tenant, world, clock or ledger, and the same reads under changed terms, a later suppression, a stale or missing source and a configured archive".to_owned(),
        world_id: "sim-m0-linked-reads-001".to_owned(),
        seed: 126,
        steps: vec![
            phase(
                "seed",
                &[
                    ("/provenance", s("Sim")),
                    ("/stores", int(13)),
                    ("/captures", int(6)),
                    ("/forecasts", int(4)),
                ],
            ),
            phase(
                "histories",
                &[
                    ("/status_pages", int(2)),
                    ("/histories", int(2)),
                    ("/captures", int(6)),
                    // Three neighbouring pairs of residence and one of occurrence, two cells each.
                    ("/revised_cells", int(8)),
                ],
            ),
            phase("captures", &[("/captures", int(6))]),
            phase(
                "forecasts",
                &[
                    ("/lanes", int(2)),
                    ("/registrations", int(4)),
                    ("/due", int(2)),
                    ("/pending", int(3)),
                    ("/loss_ppm", int(510_826)),
                ],
            ),
            phase("counts", &[("/cuts", int(24))]),
            phase(
                "availability",
                &[
                    ("/edge-before", s("res-2")),
                    ("/edge-at", s("res-2")),
                    ("/edge-after", s("res-1")),
                ],
            ),
            phase("clocks", &[("/reads_refused_early", int(4))]),
            phase("dense", &[("/rows", int(45))]),
            phase("saved", &[("/cases", int(28))]),
            phase("stale", &[("/late_score", int(234))]),
            phase("boundary", &[("/removed", int(24))]),
            phase(
                "terms",
                &[
                    ("/held_rows", int(6)),
                    ("/withdrawn_offers", int(4)),
                    ("/refused_reads", int(5)),
                ],
            ),
            phase(
                "suppressed",
                &[
                    ("/protected_rows", int(4)),
                    ("/silent_reads", int(7)),
                    ("/other_basis_answers", JsonValue::Bool(true)),
                ],
            ),
            phase(
                "archive",
                &[("/releases", int(6)), ("/refused_archives", int(6))],
            ),
            phase("resolver", &[("/refused_318", int(4))]),
            phase("unchanged", &[("/files_unchanged", JsonValue::Bool(true))]),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_changed_repeated_moved_or_lost_is_told_apart_from_the_same_number_of_rows() {
        let rows = |names: &str| names.split(' ').map(str::to_owned).collect::<Vec<_>>();
        let expected = rows("a b c d");
        assert!(same_rows("rows", &expected, &rows("a b c d")).is_ok());
        for (seen, at) in [
            ("a b x d", "row 2"),
            ("a b b d", "row 2"),
            ("a c b d", "row 1"),
            ("a b d", "row 2"),
            ("a b c", "3 rows, not 4"),
            ("a b c d d", "5 rows, not 4"),
        ] {
            let error = same_rows("rows", &expected, &rows(seen)).unwrap_err();
            assert!(error.contains(at), "{seen}: {error}");
        }
    }

    #[test]
    fn a_repeated_count_is_found_as_a_word_and_not_inside_a_digest() {
        let found = |raw| repeated(raw, filed_counts());
        assert_eq!(found("{\"n\":4211}"), Some("4211"));
        assert_eq!(found("{\"n\":6130}"), Some("6130"));
        assert_eq!(found("{\"n\":5044}"), Some("5044"));
        assert_eq!(found("US-TX,30,5322000000,observed"), Some("5322000000"));
        assert_eq!(found("\"4211ab\" 42110 x4211"), None);
        let line = r#"{"exit":0,"bytes":4211,"micros":4200,"verb":"why"}"#;
        assert_eq!(unmeasured(line), r#"{"exit":0,"verb":"why"}"#);
        let line = unmeasured(r#"{"bytes":7,"n":4211}"#);
        assert_eq!(found(&line), Some("4211"));
    }

    #[test]
    fn a_shifted_cursor_stays_inside_the_list() {
        let back = |cursor: &str| shifted(cursor).unwrap();
        assert_eq!(back("tapeinspect1:ab:1000:1"), "tapeinspect1:ab:1000:0");
        assert_eq!(back("fc1:1000:3:ab"), "fc1:1000:2:ab");
        assert!(shifted("tapeinspect1:ab:1000:0").is_err());
        assert!(shifted("tapeinspect1:ab:1000:last").is_err());
    }

    /// Every count of the tables differs from every other, so none can stand in for another.
    #[test]
    fn the_tables_name_each_count_and_release_once() {
        let counts = filed_counts();
        let distinct = counts.iter().collect::<BTreeSet<_>>().len();
        assert_eq!(counts.len(), 2 * (RELEASES.len() + 2) + 45);
        assert_eq!(distinct, counts.len());
        assert!(RELEASES.is_sorted_by(|a, b| a.at < b.at));
        let ids = entries(None).unwrap();
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), RELEASES.len());
        let by_basis = BASES.map(|(basis, _)| entries(Some(basis)).unwrap().len());
        assert_eq!(by_basis, [4, 2]);
        for (name, _, registered, cutoff) in FORECASTS {
            assert!(registered < cutoff, "{name}");
        }
    }
}
