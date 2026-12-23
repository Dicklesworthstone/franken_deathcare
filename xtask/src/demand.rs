//! `GATE-DEMAND-00` (plan §14.8): `e2e:demand-importer` (BD-045).
//!
//! The seed writes synthetic mortality vintages to disk from a literal table (`truth.tsv`) in the
//! same `manifests/` and `objects/` layout the reader consumes. Later phases read those files back
//! through the shipped importer, chain-ladder, reliability rules and release view, or through the
//! compiled `fdcare demand` verbs. The published export is audited from its text alone, against the
//! true counts, by interval arithmetic that shares no code with the release proof.
//!
//! The StatCan fixture uses the publisher's own metadata response already filed under
//! `data/snapshots/week1`, read as of 2026-11-28. Its counts are synthetic.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_claim::envelope::format_dc_instant_rfc3339;
use fdcare_core::count::CountCell;
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::native_statcan::{StatCanBatch, StatCanMetadata, parse_date};
use fdcare_core::rights::source_manifest::{
    CaptureStatus, ManifestVersion, SourceManifest as NativeManifest,
};
use fdcare_core::rights::vintage::{ADAPTER_ID, OBSERVATION_HEADER, SourceManifest, source_policy};
use fdcare_core::rights::{
    AccessState, CellKey, CellStatus, CodingVersion, FreshnessState, InputRole, LicenceLane,
    LicenceObligation, LineageNode, NotShownReason, OdblClass, RateCell, ReliabilityRule,
    SourceEditionId, SourceRights, WonderCell,
};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
use fdcare_world::demand::chain_ladder::{AdditionsProjection, FactorEstimate};
use fdcare_world::demand::release::{
    CheckedCountRelease, CountReleaseHistory, CountReleasePlan, ReleaseBatch, ReleaseCount,
    ReleaseError, ReleaseInputCell, ReleaseRate, ReleaseSupportContext, ReleaseSupportMargin,
};
use fdcare_world::demand::{
    DemandArchive, DemandCellKey, DemandCount, DemandSeries, DemandSeriesRequest, DemandSource,
    EditionReliabilityRules, ExpectedVintage, ImportedChainLadder, MortalityMeasure,
    NativeStatCanArchive, NativeStatCanInput, ReliabilityState, assess_wonder_cell,
};

use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step, parse_json};

const DIR: &str = "demand";
const WORLD: &str = "sim:W-demand-gate";
const SOURCE: DemandSource = DemandSource::WonderProvisionalResidence;
const RENDERS: usize = 10_000;
/// First synthetic release; later vintages follow at one-week spacing.
pub(crate) const RELEASE: i64 = 1_790_000_000;
pub(crate) const WEEK: i64 = 604_800;
const READ_AT: i64 = RELEASE + 8 * WEEK;
/// Statistics Canada's `getCubeMetadata` response for 13-10-0768, captured in week 1.
const STATCAN_METADATA: &str = "data/snapshots/week1/cas/blake3/94/948491cfc27d8673d5644479810805963f1a06eb67edbc3f036e6cfabd392be2";
const STATCAN_AS_OF: &str = "2026-11-28";
const USAGE: &str = "Usage: xtask demand-fixture <seed|import-replay|chain-ladder|revisions|states|reliability|export|complement|coarse|neg-export-leak|neg-export-complement|cli-revisions|cli-protected|cli-lanes|cli-show|stale-clock|cli-stale-lanes|cli-stale-show|neg-small-count|neg-tampered|neg-new-release|unchanged>\n";

/// `(slot, region, counts at v1, v2, v3)`. `None` is a cell the vintage does not publish.
/// The cohorts are the plan's toy triangle; `US-OK` carries the 12 → 11 correction.
const EXACT: [(&str, &str, [Option<u64>; 3]); 5] = [
    ("cohort-a", "US-TX", [Some(60), Some(90), Some(100)]),
    ("cohort-b", "US-TX", [Some(70), Some(100), None]),
    ("cohort-c", "US-TX", [Some(65), None, None]),
    ("2026-08", "US-OK", [Some(12), Some(11), Some(14)]),
    ("2026-08", "US-NM", [Some(0), Some(0), Some(0)]),
];

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

struct Capture {
    manifest: Vec<u8>,
    content: Vec<u8>,
    terms: Vec<u8>,
}

impl Capture {
    /// `rows` are `(slot, region, value and state)` in the frozen aggregate observation profile.
    fn new(vintage: &str, release: i64, rows: &[(String, String, String)]) -> Result<Self, String> {
        let mut text = format!("{OBSERVATION_HEADER}\n");
        for (slot, region, value) in rows {
            writeln!(
                text,
                "q-deaths,{slot},{},{region},30,{value}",
                SOURCE.measurand()
            )
            .map_err(err)?;
        }
        let content = text.into_bytes();
        let terms = b"Synthetic confirmed WONDER terms for the offline demand gate".to_vec();
        let (content_digest, terms_digest) = (Digest32::blake3(&content), Digest32::blake3(&terms));
        let policy = source_policy("1.02", SOURCE.lane()).map_err(err)?;
        let manifest = SourceManifest {
            wire_version: ManifestVersion::V2,
            content_len: Some(content.len() as u64),
            source_id: "1.02".into(),
            resolver_lane: SOURCE.lane().into(),
            adapter: ADAPTER_ID.into(),
            endpoint_url: "https://wonder.cdc.gov/mcd-icd10-provisional.html".into(),
            fetched: DcInstant::from_secs(release + 1).map_err(err)?,
            release_available_lo: DcInstant::from_secs(release).map_err(err)?,
            pull_date_utc: CivilDate::from_unix_days((release + 1).div_euclid(86_400))
                .map_err(err)?,
            data_vintage: vintage.into(),
            pop_vintage: Some("PEP-2025".into()),
            content_digest,
            terms_digest,
            content_sha256: Sha256::digest(&content),
            terms_sha256: Sha256::digest(&terms),
            rights: policy.rights(content_digest, terms_digest),
            lane: policy.licence_lane,
            edition: Some("synthetic-after-Feb-2026".into()),
            access: AccessState::OperatorControlled,
            acquisition: None,
            pii_stripped_attestation: None,
            freshness: FreshnessState::Current,
            max_age_seconds: policy.max_age_seconds,
        };
        let manifest = manifest.to_canonical_bytes().map_err(err)?;
        Ok(Self {
            manifest,
            content,
            terms,
        })
    }

    fn pin(&self) -> Digest32 {
        Digest32::blake3(&self.manifest)
    }

    fn import(&self, archive: &mut DemandArchive) -> Result<Digest32, String> {
        archive
            .import_aggregate(self.pin(), &self.manifest, &self.content, &self.terms)
            .map_err(|e| format!("FDCARE-REF-{}: {e}", e.code()))
    }
}

fn observed(count: u64) -> String {
    format!("{},observed", count * 1_000_000)
}

pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(err)?;
    }
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// The CLI's archive configuration: every manifest it may read and the digest of the whole set.
fn write_config(
    dir: &Path,
    schema: &str,
    archive: Digest32,
    pins: &[Digest32],
) -> Result<(), String> {
    let pins: Vec<String> = pins.iter().map(|pin| format!("\"{pin}\"")).collect();
    write(
        &dir.join("demand.toml"),
        format!(
            "schema = \"{schema}\"\nworld = \"{WORLD}\"\ningest_root = \"{}\"\narchive_digest = \"{archive}\"\nmanifests = [{}]\n",
            dir.join("captures").display(),
            pins.join(",")
        )
        .as_bytes(),
    )
}

fn write_captures(dir: &Path, captures: &[Capture], archive: Digest32) -> Result<(), String> {
    for capture in captures {
        let objects = dir.join("captures/objects");
        write(
            &dir.join("captures/manifests")
                .join(format!("{}.jsonl", capture.pin())),
            &capture.manifest,
        )?;
        write(
            &objects.join(Digest32::blake3(&capture.content).to_hex()),
            &capture.content,
        )?;
        write(
            &objects.join(Digest32::blake3(&capture.terms).to_hex()),
            &capture.terms,
        )?;
    }
    let pins: Vec<Digest32> = captures.iter().map(Capture::pin).collect();
    write_config(dir, "fdcare.demand-read/1", archive, &pins)
}

/// Every filed capture, read from disk and checked against its file name.
fn read_captures(dir: &Path) -> Result<Vec<Capture>, String> {
    let mut out = Vec::new();
    let mut names: Vec<PathBuf> = fs::read_dir(dir.join("captures/manifests"))
        .map_err(err)?
        .map(|entry| entry.map(|entry| entry.path()).map_err(err))
        .collect::<Result<_, _>>()?;
    names.sort();
    for path in names {
        let manifest = fs::read(&path).map_err(err)?;
        let decoded = SourceManifest::decode_canonical(&manifest).map_err(err)?;
        let object = |digest: Digest32| {
            fs::read(dir.join("captures/objects").join(digest.to_hex())).map_err(err)
        };
        let capture = Capture {
            content: object(decoded.content_digest)?,
            terms: object(decoded.terms_digest)?,
            manifest,
        };
        if path.file_stem().and_then(|stem| stem.to_str()) != Some(capture.pin().to_hex().as_str())
        {
            return Err("a filed manifest does not match its name".into());
        }
        out.push(capture);
    }
    Ok(out)
}

fn archive_of<'a>(
    captures: impl IntoIterator<Item = &'a Capture>,
) -> Result<DemandArchive, String> {
    let mut archive = DemandArchive::new();
    for capture in captures {
        capture.import(&mut archive)?;
    }
    Ok(archive)
}

fn exact_captures() -> Result<Vec<Capture>, String> {
    (0..3)
        .map(|v| {
            let rows: Vec<_> = EXACT
                .iter()
                .filter_map(|(slot, region, counts)| {
                    counts[v]
                        .map(|count| ((*slot).to_owned(), (*region).to_owned(), observed(count)))
                })
                .collect();
            Capture::new(&format!("v{}", v + 1), RELEASE + v as i64 * WEEK, &rows)
        })
        .collect()
}

/// `US-NV` is suppressed in the first release only; its later point must stay withheld.
fn protected_captures() -> Result<Vec<Capture>, String> {
    let row = |region: &str, value: String| ("2026-08".to_owned(), region.to_owned(), value);
    Ok(vec![
        Capture::new(
            "v1",
            RELEASE,
            &[
                row("US-OK", observed(12)),
                row("US-NV", ",suppressed".into()),
            ],
        )?,
        Capture::new(
            "v2",
            RELEASE + WEEK,
            &[row("US-OK", observed(11)), row("US-NV", observed(26))],
        )?,
    ])
}

fn statcan_lineage(inputs: [&[u8]; 4]) -> LineageNode {
    LineageNode {
        inputs: inputs
            .map(Digest32::blake3)
            .into_iter()
            .zip([
                InputRole::ValueSource,
                InputRole::Selection,
                InputRole::Selection,
                InputRole::Selection,
            ])
            .collect(),
        transform: Digest32::blake3(b"fdcare:statcan-native-capture:v1\0"),
        odbl: OdblClass::NotDerived,
    }
}

fn seed_statcan(dir: &Path, repo_root: &Path) -> Result<(), String> {
    let metadata =
        fs::read(repo_root.join(STATCAN_METADATA)).map_err(|e| format!("StatCan metadata: {e}"))?;
    let registry = fs::read(repo_root.join("registries/sources.toml")).map_err(err)?;
    let terms = b"Synthetic attribution terms for the offline demand gate".to_vec();
    let data = b"REF_DATE,GEO,DGUID,Age group,Sex,UOM,UOM_ID,SCALAR_FACTOR,SCALAR_ID,VECTOR,COORDINATE,VALUE,STATUS,SYMBOL,TERMINATED,DECIMALS\n2026-05-02,Ontario,2021A000235,All ages,Both sexes,Number,223,units,0,v1,1.1.1,2215,,p,,0\n".to_vec();
    let batch =
        StatCanBatch::parse(StatCanMetadata::parse(&metadata).map_err(err)?, &data).map_err(err)?;
    let inputs: [&[u8]; 4] = [&data, &metadata, &terms, &registry];
    let pins = inputs.map(Digest32::blake3);
    let lineage = statcan_lineage(inputs);
    let mut declaration = b"fdcare:statcan:operator-pii-declaration:v1\0".to_vec();
    declaration.extend_from_slice(lineage.digest().as_bytes());
    let mut rights = SourceRights::public_core(lineage.digest(), pins[2]);
    rights
        .obligations
        .insert(LicenceObligation::Attribution { text: pins[2] });
    let day = parse_date(STATCAN_AS_OF).map_err(err)?;
    let fetched = DcInstant::from_secs(day.to_unix_days() * 86_400).map_err(err)?;
    let manifest = NativeManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: "1.22".into(),
        tape_lane: "statcan-13-10-0768".into(),
        domain: "ca-native-mortality-observation".into(),
        lane: LicenceLane::CoreT0T1,
        pull_date_utc: day,
        fetched,
        data_vintage: batch.metadata.vintage_key(),
        pop_vintage: Some("synthetic-pop-2025".into()),
        cas_blake3: pins[0],
        content_sha256: Sha256::digest(&data),
        terms_sha256: Sha256::digest(&terms),
        rights,
        edition: None,
        access: AccessState::OperatorControlled,
        acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(&declaration)),
        freshness: batch.metadata.capture_freshness(fetched).map_err(err)?,
        capture_status: CaptureStatus::OperatorProvided {
            byte_len: data.len() as u64,
        },
    };
    let manifest = format!("{}\n", manifest.to_canonical_json()).into_bytes();
    let pin = Digest32::blake3(&manifest);
    let mut archive = NativeStatCanArchive::new(&registry).map_err(err)?;
    archive
        .import(
            pin,
            NativeStatCanInput {
                manifest: &manifest,
                data: &data,
                metadata: &metadata,
                terms: &terms,
                source_registry: &registry,
            },
        )
        .map_err(err)?;
    let lineage = lineage.to_canonical_bytes();
    for bytes in inputs.into_iter().chain([lineage.as_slice()]) {
        let hex = Digest32::blake3(bytes).to_hex();
        write(
            &dir.join("captures/cas/blake3").join(&hex[..2]).join(&hex),
            bytes,
        )?;
    }
    write(
        &dir.join("captures/manifests/1.22")
            .join(format!("{pin}.jsonl")),
        &manifest,
    )?;
    write_config(
        dir,
        "fdcare.native-statcan-read/1",
        archive.replay_digest(),
        &[pin],
    )
}

pub(crate) fn tree_digest(root: &Path) -> Result<String, String> {
    let mut pending = vec![root.to_path_buf()];
    let mut files = BTreeMap::new();
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).map_err(err)? {
            let path = entry.map_err(err)?.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                files.insert(
                    path.strip_prefix(root).map_err(err)?.to_path_buf(),
                    fs::read(&path).map_err(err)?,
                );
            }
        }
    }
    let mut preimage = Vec::new();
    for (name, bytes) in files {
        preimage.extend_from_slice(name.to_string_lossy().as_bytes());
        preimage.push(0);
        preimage.extend_from_slice(Digest32::blake3(&bytes).as_bytes());
    }
    Ok(Digest32::blake3(&preimage).to_hex())
}

const ARCHIVES: [&str; 3] = ["exact", "protected", "statcan"];

fn captures_digest(dir: &Path) -> Result<String, String> {
    ARCHIVES
        .iter()
        .map(|name| tree_digest(&dir.join(name).join("captures")))
        .collect::<Result<Vec<_>, _>>()
        .map(|digests| digests.join("\n"))
}

fn seed(dir: &Path, repo_root: &Path) -> Result<String, String> {
    let mut truth = "vintage\tslot\tregion\tcount\n".to_owned();
    for (slot, region, counts) in EXACT {
        for (v, count) in counts.iter().enumerate() {
            let count = count.map_or_else(|| "-".to_owned(), |count| count.to_string());
            writeln!(truth, "v{}\t{slot}\t{region}\t{count}", v + 1).map_err(err)?;
        }
    }
    write(&dir.join("truth.tsv"), truth.as_bytes())?;
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(
            WorldSelector::parse(WORLD).map_err(err)?,
            Digest32::blake3(b"synthetic demand gate world"),
        )
        .map_err(err)?,
    ])
    .map_err(err)?;
    write(&dir.join("worlds.toml"), catalog.to_toml().as_bytes())?;
    let mut vintages = 0;
    for (name, captures) in [
        ("exact", exact_captures()?),
        ("protected", protected_captures()?),
    ] {
        let archive = archive_of(&captures)?;
        vintages += captures.len();
        write_captures(&dir.join(name), &captures, archive.replay_digest())?;
    }
    seed_statcan(&dir.join("statcan"), repo_root)?;
    write(
        &dir.join("captures-digest.txt"),
        captures_digest(dir)?.as_bytes(),
    )?;
    Ok(format!(
        "{{\"ok\":true,\"provenance\":\"Sim\",\"world\":\"{WORLD}\",\"wonder_vintages\":{vintages},\"statcan_vintages\":1}}\n"
    ))
}

fn import_replay(dir: &Path) -> Result<(bool, String), String> {
    let captures = read_captures(&dir.join("exact"))?;
    let forward = archive_of(&captures)?;
    let mut again = archive_of(captures.iter().rev())?;
    let reversed = again.replay_digest();
    for capture in &captures {
        capture.import(&mut again)?;
    }
    let identical = forward.replay_digest() == reversed && again.replay_digest() == reversed;
    // Every imported cell against the literal table, and nothing beyond it.
    let truth = fs::read_to_string(dir.join("truth.tsv")).map_err(err)?;
    let mut expected = BTreeMap::new();
    for line in truth.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        if let [vintage, slot, region, count] = fields[..]
            && let Ok(count) = count.parse::<u64>()
        {
            expected.insert(
                (vintage.to_owned(), slot.to_owned(), region.to_owned()),
                count,
            );
        }
    }
    let mut imported = BTreeMap::new();
    let mut cells = 0;
    let mut hashed = true;
    for pin in forward.manifest_index() {
        let snapshot = forward.snapshot(pin).ok_or("the archive lost a snapshot")?;
        hashed &= snapshot.digest() == pin;
        for (key, count) in snapshot.cells() {
            cells += 1;
            if let DemandCount::Count(CountCell::Observed(count)) = count {
                let vintage = snapshot.manifest().data_vintage.clone();
                imported.insert((vintage, key.slot.clone(), key.region.clone()), *count);
            }
        }
    }
    // A cell in any other state would be one the table does not have.
    let equal = imported == expected && cells == expected.len();
    let ok = identical && hashed && !expected.is_empty() && equal;
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"snapshots\":{},\"cells\":{},\"cells_equal_truth\":{},\"replay_identical\":{identical},\"replay_digest\":\"{}\"}}\n",
            forward.manifest_index().len(),
            cells,
            equal,
            forward.replay_digest()
        ),
    ))
}

fn request(slot: &str, region: &str, vintages: u16) -> DemandSeriesRequest {
    DemandSeriesRequest {
        series: DemandSeries {
            source: SOURCE,
            population_vintage: "PEP-2025".into(),
            key: DemandCellKey {
                question: "q-deaths".into(),
                slot: slot.into(),
                measurand: SOURCE.measurand().into(),
                region: region.into(),
                horizon_days: 30,
            },
        },
        vintages: (0..vintages)
            .map(|lag| ExpectedVintage {
                data_vintage: format!("v{}", lag + 1),
                report_lag: lag,
            })
            .collect(),
    }
}

fn factor(fit: &ImportedChainLadder, lag: usize) -> String {
    match fit.model().factors.get(lag).map(|factor| factor.estimate) {
        Some(FactorEstimate::Estimated(value)) => format!("{}/{}", value.num(), value.den()),
        Some(other) => format!("{other:?}"),
        None => "absent".into(),
    }
}

fn chain_ladder(dir: &Path) -> Result<(bool, String), String> {
    let captures = read_captures(&dir.join("exact"))?;
    let mut requests: Vec<_> = ["cohort-a", "cohort-b", "cohort-c"]
        .map(|slot| request(slot, "US-TX", 3))
        .into();
    let fit = archive_of(&captures)?
        .fit_chain_ladder(&requests)
        .map_err(err)?;
    let mut ultimates = Vec::new();
    for request in &requests {
        let cell = request.series.digest().to_hex();
        let row = fit
            .model()
            .rows
            .iter()
            .find(|row| row.cell == cell)
            .ok_or("a cohort was not projected")?;
        ultimates.push(match row.projection {
            AdditionsProjection::Estimated { ultimate, .. } => {
                format!("{}/{}", ultimate.num(), ultimate.den())
            }
            AdditionsProjection::Unavailable(reason) => format!("{reason:?}"),
        });
    }
    // A second build from the stored files, with files and requests in the opposite order.
    requests.reverse();
    let rebuilt = archive_of(captures.iter().rev())?
        .fit_chain_ladder(&requests)
        .map_err(err)?;
    let ok = fit.digest() == rebuilt.digest() && fit.model() == rebuilt.model();
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"rebuild_identical\":{ok},\"f1\":\"{}\",\"f2\":\"{}\",\"ultimates\":[\"{}\"],\"fit_digest\":\"{}\"}}\n",
            factor(&fit, 0),
            factor(&fit, 1),
            ultimates.join("\",\""),
            fit.digest()
        ),
    ))
}

fn revisions(dir: &Path) -> Result<(bool, String), String> {
    let archive = archive_of(&read_captures(&dir.join("exact"))?)?;
    let fit = archive
        .fit_chain_ladder(&[request("2026-08", "US-OK", 3)])
        .map_err(err)?;
    let [first, second] = &fit.model().factors[..] else {
        return Err("three vintages have two development steps".into());
    };
    // 12 → 11 is one removal beside zero additions; 11 → 14 is three additions.
    let split = [
        (first.additions, first.removals),
        (second.additions, second.removals),
    ];
    let ok = split == [(0, 1), (3, 0)] && factor(&fit, 0) == "1/1";
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"added_1\":{},\"removed_1\":{},\"added_2\":{},\"removed_2\":{},\"f1\":\"{}\"}}\n",
            split[0].0,
            split[0].1,
            split[1].0,
            split[1].1,
            factor(&fit, 0)
        ),
    ))
}

fn states(dir: &Path) -> Result<(bool, String), String> {
    let count = |name: &str, region: &str| -> Result<Option<DemandCount>, String> {
        let archive = archive_of(&read_captures(&dir.join(name))?)?;
        let snapshot = archive
            .manifest_index()
            .into_iter()
            .filter_map(|pin| archive.snapshot(pin))
            .find(|snapshot| snapshot.manifest().data_vintage == "v1")
            .ok_or("the first vintage is missing")?;
        Ok(snapshot
            .cells()
            .iter()
            .find(|(key, _)| key.region == region)
            .map(|(_, count)| *count))
    };
    let zero = count("exact", "US-NM")? == Some(DemandCount::Count(CountCell::Observed(0)));
    let interval = count("protected", "US-NV")?
        == Some(DemandCount::Count(CountCell::Suppressed { lo: 0, hi: 9 }));
    Ok((
        zero && interval,
        format!(
            "{{\"ok\":{},\"released_zero_is_observed\":{zero},\"suppressed_is_interval_0_9\":{interval}}}\n",
            zero && interval
        ),
    ))
}

/// One interpreted cell. `None` is suppressed by the source, whatever the true count was.
fn input_cell(
    geo: &str,
    count: Option<u64>,
    vintage: Digest32,
    rights: &SourceRights,
) -> Result<ReleaseInputCell, String> {
    let edition = SourceEditionId::new("1.02", "synthetic-after-Feb-2026")?;
    let rate = |count: u64| {
        let value = i64::try_from(count).map_err(err)? * 1_000;
        Ok::<_, String>(RateCell::Released {
            value_per_100k_micros: value,
            ci95_lo_micros: value * 7 / 10,
            ci95_hi_micros: value * 13 / 10,
        })
    };
    Ok(ReleaseInputCell {
        cell: WonderCell {
            key: CellKey {
                geo: geo.into(),
                period: "2026-08".into(),
                stratum: "all-age".into(),
            },
            vintage,
            edition: edition.clone(),
            count: count.map_or_else(CountCell::wonder_suppressed, CountCell::Observed),
            source_support: count.is_none().then_some((1, 9)),
            status: if count.is_none() {
                CellStatus::SuppressedBySource
            } else {
                CellStatus::Released
            },
            rate: count.map_or(Ok(RateCell::NotShown(NotShownReason::Suppressed)), rate)?,
            pop_vintage: "PEP-2025".into(),
            report_lag_weeks: 4,
            coding: CodingVersion::Icd10Provisional,
            revision: None,
        },
        rules: EditionReliabilityRules {
            edition,
            all_age: Some(ReliabilityRule::MaxRelativeCiWidth { pct: 160 }),
            infant: None,
        },
        rights: rights.clone(),
    })
}

fn reliability() -> Result<(bool, String), String> {
    let rights =
        SourceRights::public_core(Digest32::blake3(b"reliability"), Digest32::blake3(b"terms"));
    let after = input_cell(
        "synthetic-county",
        Some(12),
        Digest32::blake3(b"after"),
        &rights,
    )?;
    let mut before = after.clone();
    before.cell.vintage = Digest32::blake3(b"before");
    before.cell.edition.edition = "synthetic-before-Feb-2026".into();
    before.rules.edition = before.cell.edition.clone();
    before.rules.all_age = Some(ReliabilityRule::MinDeaths(20));
    let state = |input: &ReleaseInputCell, measure, rules: &EditionReliabilityRules| {
        assess_wonder_cell(&input.cell, measure, rules)
            .map(|assessment| assessment.tag().source_state)
    };
    // The same 12 deaths: unreliable below the old floor of 20, reliable under the new width rule.
    let old = state(&before, MortalityMeasure::AllAge, &before.rules).map_err(err)?;
    let new = state(&after, MortalityMeasure::AllAge, &after.rules).map_err(err)?;
    let crossed = state(&before, MortalityMeasure::AllAge, &after.rules)
        .err()
        .map_or(0, |e| e.code());
    let unnamed = state(&after, MortalityMeasure::Infant, &after.rules)
        .err()
        .map_or(0, |e| e.code());
    let mut infant_rules = after.rules.clone();
    infant_rules.infant = Some(ReliabilityRule::MinDeaths(20));
    let infant = state(&after, MortalityMeasure::Infant, &infant_rules).map_err(err)?;
    let all_age = state(&after, MortalityMeasure::AllAge, &infant_rules).map_err(err)?;
    let ok = (old, new) == (ReliabilityState::Unreliable, ReliabilityState::Reliable)
        && (infant, all_age) == (ReliabilityState::Unreliable, ReliabilityState::Reliable)
        && (crossed, unnamed) == (271, 728);
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"before_edition\":\"{old:?}\",\"after_edition\":\"{new:?}\",\"later_rule_on_earlier_cell\":{crossed},\"infant\":\"{infant:?}\",\"all_age\":\"{all_age:?}\",\"infant_without_its_rule\":{unnamed}}}\n"
        ),
    ))
}

/// Fixed-seed SplitMix64: the export must be the same on every run.
pub(crate) struct Random(u64);

impl Random {
    pub(crate) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % bound
    }
}

const TOTAL: &str = "total";

fn geo_key(geo: &str) -> CellKey {
    CellKey {
        geo: geo.into(),
        period: "2026-08".into(),
        stratum: "all-age".into(),
    }
}

/// A one-period table whose total is the sum of its members, with a mask fixed before any value.
fn plan(members: &[String], mask: &[&str]) -> Result<CountReleasePlan, ReleaseError> {
    let mut universe: Vec<CellKey> = members.iter().map(|member| geo_key(member)).collect();
    let margin = ReleaseSupportMargin {
        total: geo_key(TOTAL),
        members: universe.clone(),
    };
    universe.push(geo_key(TOTAL));
    CountReleasePlan::new(
        ReleaseSupportContext {
            source: SOURCE,
            source_id: "1.02".into(),
            measure: MortalityMeasure::AllAge,
            declaration: Digest32::blake3(b"synthetic demand gate table"),
        },
        universe,
        vec![margin],
        mask.iter().map(|geo| geo_key(geo)).collect(),
    )
}

fn preview(
    history: &CountReleaseHistory,
    vintage: Digest32,
    cells: &[ReleaseInputCell],
) -> Result<CheckedCountRelease, ReleaseError> {
    history.preview(ReleaseBatch {
        source: SOURCE,
        vintage,
        declaration: history.plan().context().declaration,
        cells,
    })
}

#[derive(Default)]
struct Export {
    text: String,
    truth: String,
    tables: usize,
    refused: usize,
}

/// Import random tables and publish the views the release check allows until `RENDERS` rows exist.
/// The true counts go only to `truth`; the pipeline sees what a publisher would file.
fn build_export(renders: usize) -> Result<Export, String> {
    let mut random = Random(45);
    let mut out = Export {
        text: "render\ttable\tcell\tcount\trate\n".into(),
        truth: "table\tcell\tcount\n".into(),
        ..Export::default()
    };
    let mut rendered = 0;
    for attempt in 0..renders * 4 {
        let members: Vec<String> = (0..3 + random.below(6))
            .map(|i| format!("cell-{i}"))
            .collect();
        let mask: Vec<&str> = match random.below(4) {
            0 => vec![TOTAL],
            1 => vec![TOTAL, &members[0]],
            2 => vec![&members[0], &members[1]],
            _ => vec![&members[2]],
        };
        let mut counts: Vec<(String, u64)> = members
            .iter()
            .map(|member| {
                let count = match random.below(10) {
                    0 => 0,
                    1..=3 => 1 + random.below(9),
                    _ => 10 + random.below(390),
                };
                (member.clone(), count)
            })
            .collect();
        counts.push((TOTAL.into(), counts.iter().map(|(_, count)| count).sum()));
        let rows: Vec<_> = counts
            .iter()
            .map(|(geo, count)| {
                let value = if (1..=9).contains(count) {
                    ",suppressed".into()
                } else {
                    observed(*count)
                };
                ("2026-08".to_owned(), geo.clone(), value)
            })
            .collect();
        let archive = archive_of(&[Capture::new(&format!("table-{attempt}"), RELEASE, &rows)?])?;
        let vintage = archive.manifest_index()[0];
        let snapshot = archive
            .snapshot(vintage)
            .ok_or("the table was not imported")?;
        let cells = snapshot
            .cells()
            .iter()
            .map(|(key, count)| {
                match count {
                    DemandCount::Count(CountCell::Observed(count)) => Ok(Some(*count)),
                    DemandCount::Count(CountCell::Suppressed { .. }) => Ok(None),
                    other => Err(format!("unexpected imported state {other:?}")),
                }
                .and_then(|count| {
                    input_cell(&key.region, count, vintage, &snapshot.manifest().rights)
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let history = CountReleaseHistory::new(plan(&members, &mask).map_err(err)?);
        let view = match preview(&history, vintage, &cells) {
            Ok(view) => view,
            // A refused table publishes nothing. No other code is an expected outcome here.
            Err(error) if error.code() == 255 => {
                out.refused += 1;
                continue;
            }
            Err(error) => return Err(format!("FDCARE-REF-{}: {error}", error.code())),
        };
        for (geo, count) in &counts {
            writeln!(out.truth, "{}\t{geo}\t{count}", out.tables).map_err(err)?;
        }
        for row in view.rows() {
            let count = match row.count {
                ReleaseCount::Exact(count) => count.to_string(),
                ReleaseCount::Withheld(_) => "withheld".into(),
            };
            let rate = match row.rate {
                ReleaseRate::Source {
                    value_per_100k_micros,
                    ..
                } => value_per_100k_micros.to_string(),
                ReleaseRate::Withheld(_) => "withheld".into(),
            };
            writeln!(
                out.text,
                "{rendered}\t{}\t{}\t{count}\t{rate}",
                out.tables, row.key.geo
            )
            .map_err(err)?;
            rendered += 1;
        }
        out.tables += 1;
        if rendered >= renders {
            return Ok(out);
        }
    }
    Err("too few tables passed the release check".into())
}

#[derive(Debug, Default, PartialEq, Eq)]
struct ExportAudit {
    renders: usize,
    published: usize,
    withheld: usize,
    withheld_small: usize,
    /// A published count from 1 to 9.
    small: usize,
    /// A published count that is not the true one.
    wrong: usize,
    /// A withheld count of 0 to 9 that the table's published numbers bound more tightly than 0 to 9.
    narrowed: usize,
    /// A rate printed beside a withheld count.
    rates: usize,
}

/// Read the export as an outsider would, plus the true counts to mark what must stay hidden.
///
/// The attacker also knows which withheld counts are 10 or more, because the source publishes them.
/// One sum with independent bounds has exact extremes, so this needs no solver.
fn audit_export(text: &str, truth: &str) -> Result<ExportAudit, String> {
    let mut counts = BTreeMap::new();
    for line in truth.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        let [table, cell, count] = fields[..] else {
            return Err("malformed truth row".into());
        };
        counts.insert((table, cell), count.parse::<u64>().map_err(err)?);
    }
    let mut audit = ExportAudit::default();
    let mut tables: BTreeMap<&str, BTreeMap<&str, Option<u64>>> = BTreeMap::new();
    for (index, line) in text.lines().skip(1).enumerate() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [render, table, cell, count, rate] = fields[..] else {
            return Err("malformed export row".into());
        };
        if render != index.to_string() {
            return Err(format!("render {index} is missing or out of order"));
        }
        let actual = *counts
            .get(&(table, cell))
            .ok_or("the export names an undeclared cell")?;
        let printed = (count != "withheld")
            .then(|| count.parse::<u64>().map_err(err))
            .transpose()?;
        audit.renders += 1;
        match printed {
            Some(count) => {
                audit.published += 1;
                audit.small += usize::from((1..=9).contains(&count));
                audit.wrong += usize::from(count != actual);
            }
            None => {
                audit.withheld += 1;
                audit.withheld_small += usize::from(actual <= 9);
                audit.rates += usize::from(rate != "withheld");
            }
        }
        tables.entry(table).or_default().insert(cell, printed);
    }
    for (table, cells) in &tables {
        let Some(Some(total)) = cells.get(TOTAL) else {
            continue; // Without a total no equality joins the members.
        };
        let members = || cells.iter().filter(|(cell, _)| **cell != TOTAL);
        let shown: u64 = members().filter_map(|(_, count)| *count).sum();
        let residual = total
            .checked_sub(shown)
            .ok_or("published members exceed their total")?;
        let hidden: Vec<u64> = members()
            .filter(|(_, count)| count.is_none())
            .map(|(cell, _)| counts[&(*table, *cell)])
            .collect();
        for (index, _) in hidden.iter().enumerate().filter(|(_, count)| **count <= 9) {
            let others = || {
                hidden
                    .iter()
                    .enumerate()
                    .filter(move |(other, _)| *other != index)
                    .map(|(_, count)| *count)
            };
            let least: u64 = others().map(|count| if count >= 10 { 10 } else { 0 }).sum();
            let most = others().try_fold(0_u64, |sum, count| (count <= 9).then_some(sum + 9));
            let low = most.map_or(0, |most| residual.saturating_sub(most));
            let high = residual.saturating_sub(least);
            audit.narrowed += usize::from(low > 0 || high < 9);
        }
    }
    Ok(audit)
}

fn export_report(text: &str, truth: &str) -> Result<(bool, String), String> {
    let audit = audit_export(text, truth)?;
    // A sample that hid nothing or showed nothing would prove nothing.
    let covered = audit.renders >= RENDERS && audit.published > 0 && audit.withheld_small > 0;
    let ok = covered && audit.small + audit.wrong + audit.narrowed + audit.rates == 0;
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"gate\":\"GATE-DEMAND-00\",\"enough_renders\":{},\"renders\":{},\"published\":{},\"withheld\":{},\"withheld_small\":{},\"published_1_to_9\":{},\"wrong_values\":{},\"narrowed\":{},\"rates_beside_withheld\":{}}}\n",
            audit.renders >= RENDERS,
            audit.renders,
            audit.published,
            audit.withheld,
            audit.withheld_small,
            audit.small,
            audit.wrong,
            audit.narrowed,
            audit.rates
        ),
    ))
}

/// Publish true counts in place of `withheld` in one table: a single small count, or every
/// neighbour of a small count beside the published total.
fn leak(text: &str, truth: &str, neighbours: bool) -> Result<String, String> {
    let counts: BTreeMap<(&str, &str), &str> = truth
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.split('\t');
            Some(((fields.next()?, fields.next()?), fields.next()?))
        })
        .collect();
    let rows: Vec<Vec<&str>> = text
        .lines()
        .skip(1)
        .map(|line| line.split('\t').collect())
        .collect();
    let small = |row: &[&str]| {
        row[3] == "withheld"
            && matches!(counts.get(&(row[1], row[2])), Some(count) if count.len() == 1 && *count != "0")
    };
    let target = rows
        .iter()
        .find(|row| {
            small(row)
                && (!neighbours
                    || rows.iter().filter(|other| other[1] == row[1]).all(|other| {
                        other[2] == row[2] || !small(other) && counts[&(other[1], other[2])] != "0"
                    }) && rows.iter().any(|other| {
                        other[1] == row[1] && other[2] == TOTAL && other[3] != "withheld"
                    }))
        })
        .ok_or("no table offers this leak")?;
    let mut out = "render\ttable\tcell\tcount\trate\n".to_owned();
    for row in &rows {
        let same_cell = row[2] == target[2];
        let open = row[1] == target[1] && row[3] == "withheld" && same_cell != neighbours;
        let count = if open {
            counts[&(row[1], row[2])]
        } else {
            row[3]
        };
        writeln!(
            out,
            "{}\t{}\t{}\t{count}\t{}",
            row[0], row[1], row[2], row[4]
        )
        .map_err(err)?;
    }
    Ok(out)
}

/// `a + b + p = total` with `p` suppressed. Each release alone is safe; together they give `p`.
fn complement() -> Result<(bool, String), String> {
    let rights =
        SourceRights::public_core(Digest32::blake3(b"complement"), Digest32::blake3(b"terms"));
    let members = ["a", "b", "p"].map(str::to_owned);
    let cells = |vintage: Digest32| -> Result<Vec<ReleaseInputCell>, String> {
        [
            ("a", Some(40)),
            ("b", Some(55)),
            ("p", None),
            (TOTAL, Some(99)),
        ]
        .into_iter()
        .map(|(geo, count)| input_cell(geo, count, vintage, &rights))
        .collect()
    };
    let vintage = Digest32::blake3(b"complement-v1");
    let view = |mask: &[&str]| -> Result<
        (
            CountReleaseHistory,
            Result<CheckedCountRelease, ReleaseError>,
        ),
        String,
    > {
        let history = CountReleaseHistory::new(plan(&members, mask).map_err(err)?);
        let view = preview(&history, vintage, &cells(vintage)?);
        Ok((history, view))
    };
    let code = |error: Option<ReleaseError>| error.map_or(0, ReleaseError::code);
    let (mut history, first) = view(&[TOTAL, "a"])?;
    let (_, second) = view(&[TOTAL, "b"])?;
    let (first, second) = (first.map_err(err)?, second.map_err(err)?);
    history.retain(first).map_err(err)?;
    let retained = history.digest();
    // The second mask cannot join the first one's history, and one mask with both is refused whole.
    let joined = code(history.retain(second).err());
    let both = code(view(&[TOTAL, "a", "b"])?.1.err());
    let direct = code(view(&["p"])?.1.err());
    let ok = (joined, both, direct) == (248, 255, 255) && history.digest() == retained;
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"each_alone_is_released\":true,\"second_view_joined\":{joined},\"both_in_one_view\":{both},\"protected_cell_requested\":{direct}}}\n"
        ),
    ))
}

/// A coarser total is shown at its own support, never split into members or summed from them.
fn coarse() -> Result<(bool, String), String> {
    let rights = SourceRights::public_core(Digest32::blake3(b"coarse"), Digest32::blake3(b"terms"));
    let members = ["a", "b", "p"].map(str::to_owned);
    let history = CountReleaseHistory::new(plan(&members, &[TOTAL]).map_err(err)?);
    let vintage = Digest32::blake3(b"coarse-v1");
    let mut cells = Vec::new();
    for (geo, count) in [
        ("a", Some(40)),
        ("b", Some(55)),
        ("p", None),
        (TOTAL, Some(99)),
    ] {
        cells.push(input_cell(geo, count, vintage, &rights)?);
    }
    let view = preview(&history, vintage, &cells).map_err(err)?;
    let shown: Vec<_> = view
        .rows()
        .iter()
        .filter_map(|row| match row.count {
            ReleaseCount::Exact(count) => Some((row.key.geo.as_str(), count)),
            ReleaseCount::Withheld(_) => None,
        })
        .collect();
    let own_support = shown == [(TOTAL, 99)];
    let total = cells.last_mut().ok_or("the table has no total")?;
    total.cell.count = CountCell::MissingShutdown;
    total.cell.status = CellStatus::NotShown(NotShownReason::Unavailable);
    total.cell.rate = RateCell::NotShown(NotShownReason::Unavailable);
    let missing = preview(&history, vintage, &cells)
        .err()
        .map_or(0, ReleaseError::code);
    let ok = own_support && missing == 255;
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"only_the_total_is_shown\":{own_support},\"missing_total_from_members\":{missing}}}\n"
        ),
    ))
}

fn stale_clock(repo_root: &Path) -> Result<(bool, String), String> {
    let metadata =
        StatCanMetadata::parse(&fs::read(repo_root.join(STATCAN_METADATA)).map_err(err)?)
            .map_err(err)?;
    let as_of = parse_date(STATCAN_AS_OF).map_err(err)?;
    let release_age = as_of.days_since(metadata.release_date);
    let silent = match metadata.freshness(as_of).map_err(err)? {
        FreshnessState::Stale { silent_days } => silent_days,
        _ => 0,
    };
    let ok = silent == 210 && release_age == 142;
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"cube_end\":\"{}\",\"release\":\"{}\",\"silent_days\":{silent},\"release_age_days\":{release_age}}}\n",
            metadata.cube_end, metadata.release_date
        ),
    ))
}

fn asked(
    root: &Path,
    binary: Option<&Path>,
    archive: &Path,
    args: &[&str],
    at: i64,
) -> Result<Command, String> {
    let binary = binary
        .ok_or("the compiled fdcare binary is required (FDCARE_BIN)")?
        .canonicalize()
        .map_err(err)?;
    if binary.file_stem().and_then(|stem| stem.to_str()) != Some("fdcare") {
        return Err("refusing to invoke a binary other than fdcare".into());
    }
    let dir = root.join(DIR);
    let mut command = Command::new(binary);
    command
        .env_clear()
        .current_dir(root)
        .arg("demand")
        .args(args)
        .arg("--json")
        .env("FDCARE_WORLD", WORLD)
        .env("FDCARE_WORLD_CATALOG", dir.join("worlds.toml"))
        .env("FDCARE_DEMAND_CONFIG", archive.join("demand.toml"))
        .env("FDCARE_TRACE_LOG", dir.join("fdcare-trace.jsonl"))
        .envs([crate::e2e::run::TRACE_KEY])
        .env("SOURCE_DATE_EPOCH", at.to_string());
    Ok(command)
}

fn fdcare(
    root: &Path,
    binary: Option<&Path>,
    archive: &Path,
    args: &[&str],
    at: i64,
) -> Result<(i32, String, String), String> {
    crate::atlas::answer(&mut asked(root, binary, archive, args, at)?)
}

/// `fdcare demand` over one filed WONDER archive when every release is out, not yet run.
pub(crate) fn command(
    root: &Path,
    binary: Option<&Path>,
    archive: &str,
    args: &[&str],
) -> Result<Command, String> {
    asked(root, binary, &root.join(DIR).join(archive), args, READ_AT)
}

/// What `fdcare demand` answers over one filed WONDER archive when every release is out.
pub(crate) fn read(
    root: &Path,
    binary: Option<&Path>,
    archive: &str,
    args: &[&str],
) -> Result<(i32, String, String), String> {
    fdcare(root, binary, &root.join(DIR).join(archive), args, READ_AT)
}

fn at<'a>(value: &'a JsonValue, path: &[&str]) -> Option<&'a JsonValue> {
    path.iter().try_fold(value, |value, key| {
        value.as_object().and_then(|object| object.get(*key))
    })
}

/// The revision steps the CLI printed, with each referenced claim resolved to its number.
fn printed_revisions(stdout: &str) -> Result<(Vec<String>, usize), String> {
    let envelope = parse_json(stdout.trim()).map_err(err)?;
    let claims = at(&envelope, &["data", "claims"])
        .and_then(JsonValue::as_array)
        .unwrap_or(&[]);
    let number = |id: &str| -> Result<String, String> {
        let claim = claims
            .iter()
            .find(|claim| at(claim, &["id"]).and_then(JsonValue::as_str) == Some(id))
            .ok_or("a revision names a claim that is not in its envelope")?;
        match (at(claim, &["repr", "lo"]), at(claim, &["repr", "hi"])) {
            (Some(lo), Some(hi)) if lo == hi => {
                Ok(lo.to_canonical_json().trim_end_matches(".0").to_owned())
            }
            _ => Err("a revision count is not one exact number".into()),
        }
    };
    let mut out = Vec::new();
    for step in at(&envelope, &["data", "demand", "steps"])
        .and_then(JsonValue::as_array)
        .ok_or("no revision steps")?
    {
        let state = at(step, &["change", "state"])
            .and_then(JsonValue::as_str)
            .ok_or("a step has no state")?;
        let reference =
            |name: &str| at(step, &["change", "claim_refs", name]).and_then(JsonValue::as_str);
        out.push(match (reference("added"), reference("removed")) {
            (Some(added), Some(removed)) => {
                format!("{state}:+{}-{}", number(added)?, number(removed)?)
            }
            _ => state.to_owned(),
        });
    }
    Ok((out, claims.len()))
}

/// How often one of `hidden` stands in `answer` as a number of its own. One inside a word or a digest
/// is no match, and neither is the month or day of `clock`, the time the answer was asked for.
fn numbers_shown(answer: &str, clock: &str, hidden: &[&str]) -> usize {
    answer
        .replace(clock, "")
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| hidden.contains(word))
        .count()
}

/// Neither the suppressed cell nor the one that would give it away by subtraction prints a number:
/// not the 26 filed for the first in a later release, nor the 12 and 11 of the second.
fn cli_protected(root: &Path, binary: Option<&Path>) -> Result<(i32, String, String), String> {
    let dir = root.join(DIR).join("protected");
    let mut states = Vec::new();
    let mut claims = 0;
    let mut counts_shown = 0;
    for (geo, hidden) in [("US-NV", &["26"][..]), ("US-OK", &["12", "11"][..])] {
        let out = fdcare(root, binary, &dir, &["revisions", "--geo", geo], READ_AT)?;
        if out.0 != 0 {
            return Ok(out);
        }
        let (steps, made) = printed_revisions(&out.1)?;
        states.push(format!("\"{geo}\":[\"{}\"]", steps.join("\",\"")));
        claims += made;
        let envelope = parse_json(out.1.trim()).map_err(err)?;
        let demand = at(&envelope, &["data", "demand"]).ok_or("no demand data")?;
        let clock = format_dc_instant_rfc3339(DcInstant::from_secs(READ_AT).map_err(err)?);
        counts_shown += numbers_shown(&demand.to_canonical_json(), &clock, hidden);
    }
    let ok = claims + counts_shown == 0;
    Ok((
        i32::from(!ok) * 8,
        format!(
            "{{\"ok\":{ok},\"states\":{{{}}},\"claims\":{claims},\"counts_shown\":{counts_shown}}}\n",
            states.join(",")
        ),
        String::new(),
    ))
}

fn cli_revisions(
    root: &Path,
    binary: Option<&Path>,
    archive: &str,
) -> Result<(i32, String, String), String> {
    let dir = root.join(DIR).join(archive);
    let out = fdcare(
        root,
        binary,
        &dir,
        &["revisions", "--geo", "US-OK"],
        READ_AT,
    )?;
    if out.0 != 0 {
        return Ok(out);
    }
    let (steps, claims) = printed_revisions(&out.1)?;
    let again = fdcare(
        root,
        binary,
        &dir,
        &["revisions", "--geo", "US-OK"],
        READ_AT,
    )?;
    Ok((
        0,
        format!(
            "{{\"ok\":true,\"steps\":[\"{}\"],\"claims\":{claims},\"byte_identical\":{}}}\n",
            steps.join("\",\""),
            again.1 == out.1
        ),
        String::new(),
    ))
}

/// A published count of 5 in an otherwise valid capture, filed with correct digests.
fn neg_small_count(root: &Path, binary: Option<&Path>) -> Result<(i32, String, String), String> {
    let dir = root.join(DIR).join("forged-small-count");
    let capture = Capture::new(
        "v1",
        RELEASE,
        &[("2026-08".into(), "US-NV".into(), observed(5))],
    )?;
    write_captures(
        &dir,
        &[capture],
        Digest32::blake3(b"no archive can admit this capture"),
    )?;
    fdcare(root, binary, &dir, &["revisions"], READ_AT)
}

/// A read begun before the newest release was filed, and continued after it.
fn neg_new_release(root: &Path, binary: Option<&Path>) -> Result<(i32, String, String), String> {
    let dir = root.join(DIR).join("before-release");
    let captures = exact_captures()?;
    let before = &captures[..2];
    write_captures(&dir, before, archive_of(before)?.replay_digest())?;
    let first = fdcare(root, binary, &dir, &["revisions", "--limit", "1"], READ_AT)?;
    let first = parse_json(first.1.trim()).map_err(err)?;
    let cursor = at(&first, &["page", "next_cursor"])
        .and_then(JsonValue::as_str)
        .ok_or("the revisions fit on one page")?;
    let args = ["revisions", "--limit", "1", "--cursor", cursor];
    read(root, binary, "exact", &args)
}

/// The exact archive with one digit changed in one stored content object.
fn neg_tampered(root: &Path, binary: Option<&Path>) -> Result<(i32, String, String), String> {
    let source = root.join(DIR).join("exact");
    let dir = root.join(DIR).join("forged-content");
    let captures = read_captures(&source)?;
    let archive = archive_of(&captures)?.replay_digest();
    write_captures(&dir, &captures, archive)?;
    let content = String::from_utf8(captures[0].content.clone()).map_err(err)?;
    let altered = content.replacen("2026-08", "2026-09", 1);
    if altered == content {
        return Err("the capture has nothing to alter".into());
    }
    write(
        &dir.join("captures/objects")
            .join(Digest32::blake3(&captures[0].content).to_hex()),
        altered.as_bytes(),
    )?;
    fdcare(root, binary, &dir, &["revisions"], READ_AT)
}

fn run(
    phase: &str,
    root: &Path,
    repo_root: &Path,
    binary: Option<&Path>,
) -> Result<(i32, String, String), String> {
    let dir = root.join(DIR);
    let verdict = |(ok, out): (bool, String)| (i32::from(!ok) * 8, out, String::new());
    let file = |name: &str| fs::read_to_string(dir.join(name)).map_err(|e| format!("{name}: {e}"));
    let statcan = |args: &[&str]| -> Result<(i32, String, String), String> {
        let at = parse_date(STATCAN_AS_OF).map_err(err)?.to_unix_days() * 86_400 + 3_600;
        fdcare(root, binary, &dir.join("statcan"), args, at)
    };
    let wonder = |args: &[&str]| fdcare(root, binary, &dir.join("exact"), args, READ_AT);
    match phase {
        "seed" => seed(&dir, repo_root).map(|out| (0, out, String::new())),
        "import-replay" => import_replay(&dir).map(verdict),
        "chain-ladder" => chain_ladder(&dir).map(verdict),
        "revisions" => revisions(&dir).map(verdict),
        "states" => states(&dir).map(verdict),
        "reliability" => reliability().map(verdict),
        "export" => {
            let export = build_export(RENDERS)?;
            write(&dir.join("export.tsv"), export.text.as_bytes())?;
            write(&dir.join("export-truth.tsv"), export.truth.as_bytes())?;
            let (ok, report) = export_report(&export.text, &export.truth)?;
            let tail = format!(
                ",\"tables\":{},\"tables_refused\":{}}}\n",
                export.tables, export.refused
            );
            Ok(verdict((ok, report.replace("}\n", &tail))))
        }
        "complement" => complement().map(verdict),
        "coarse" => coarse().map(verdict),
        "neg-export-leak" | "neg-export-complement" => {
            let truth = file("export-truth.tsv")?;
            let altered = leak(
                &file("export.tsv")?,
                &truth,
                phase == "neg-export-complement",
            )?;
            export_report(&altered, &truth).map(verdict)
        }
        "cli-revisions" => cli_revisions(root, binary, "exact"),
        "cli-protected" => cli_protected(root, binary),
        "cli-lanes" => wonder(&["lanes", "--source", SOURCE.lane()]),
        "cli-show" => wonder(&["show", "--geo", "US-TX", "--basis", "Residence"]),
        "stale-clock" => stale_clock(repo_root).map(verdict),
        "cli-stale-lanes" => statcan(&["lanes", "--source", "1.22"]),
        "cli-stale-show" => statcan(&["show", "--source", "1.22", "--geo", "Ontario"]),
        "neg-small-count" => neg_small_count(root, binary),
        "neg-tampered" => neg_tampered(root, binary),
        "neg-new-release" => neg_new_release(root, binary),
        "unchanged" => {
            let ok = file("captures-digest.txt")? == captures_digest(&dir)?;
            Ok(verdict((
                ok,
                format!("{{\"ok\":{ok},\"captures_unchanged\":{ok}}}\n"),
            )))
        }
        _ => Ok((
            2,
            String::new(),
            format!("FDCARE-REF-346: unknown phase '{phase}'\n{USAGE}"),
        )),
    }
}

/// Phase entry point used by the shared harness.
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
    world_dir
        .canonicalize()
        .map_err(err)
        .and_then(|root| run(phase, &root, repo_root, fdcare_bin))
        .unwrap_or_else(|e| (5, String::new(), format!("demand fixture failed: {e}\n")))
}

/// CLI entry point for `xtask demand-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let world_dir = var("FDCARE_WORLD_DIR")
        .unwrap_or_else(|| repo_root.join("target/test-logs/demand-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (5, String::new(), format!("demand fixture sandbox: {e}\n"));
    }
    execute_in_sandbox(args, &world_dir, repo_root, var("FDCARE_BIN").as_deref())
}

/// `e2e:demand-importer`: every clause of `GATE-DEMAND-00`.
#[must_use]
pub fn e2e_script() -> Script {
    let step = |phase: &str, expect: Expect, paths: &[(&str, JsonValue)]| {
        let expect = paths
            .iter()
            .try_fold(expect, |expect, (path, value)| {
                expect.with_json_path(path, value.clone())
            })
            .expect("demand expectation");
        Step::new(
            phase,
            vec!["xtask".into(), "demand-fixture".into(), phase.into()],
            expect,
        )
    };
    let refuse = |phase: &str, exit: i32, code: u16| {
        step(
            phase,
            Expect::ok()
                .with_exit(exit)
                .with_refusal(RefusalCode::from_u16(code)),
            &[("/status", JsonValue::str("refused"))],
        )
    };
    let yes = || JsonValue::Bool(true);
    let no = || JsonValue::Bool(false);
    let int = |value: i128| JsonValue::Int(value);
    let s = |value: &str| JsonValue::str(value);
    Script {
        name: "demand-importer".to_owned(),
        description: "GATE-DEMAND-00: stored vintages re-import to one digest in any order and equal the literal table; the chain-ladder rebuilds identically; 12 to 11 is one removal; zero, suppressed and edition rules stay distinct; 10,000 rendered cells, withheld ones among them, show no count from 1 to 9 and narrow no protected cell; StatCan as filed on 2026-11-28 renders Stale".to_owned(),
        world_id: "sim-demand-importer-001".to_owned(),
        seed: 45,
        steps: vec![
            step("seed", Expect::ok(), &[("/ok", yes()), ("/provenance", s("Sim")), ("/wonder_vintages", int(5)), ("/statcan_vintages", int(1))]),
            step("import-replay", Expect::ok(), &[("/snapshots", int(3)), ("/cells", int(12)), ("/cells_equal_truth", yes()), ("/replay_identical", yes())]),
            step("chain-ladder", Expect::ok(), &[("/rebuild_identical", yes()), ("/f1", s("19/13")), ("/f2", s("10/9")), ("/ultimates/0", s("100/1")), ("/ultimates/1", s("1000/9")), ("/ultimates/2", s("950/9"))]),
            step("revisions", Expect::ok(), &[("/added_1", int(0)), ("/removed_1", int(1)), ("/added_2", int(3)), ("/removed_2", int(0)), ("/f1", s("1/1"))]),
            step("cli-revisions", Expect::ok(), &[("/steps/0", s("DerivedNet:+0-1")), ("/steps/1", s("DerivedNet:+3-0")), ("/claims", int(4)), ("/byte_identical", yes())]),
            step("states", Expect::ok(), &[("/released_zero_is_observed", yes()), ("/suppressed_is_interval_0_9", yes())]),
            step("cli-protected", Expect::ok(), &[("/states/US-NV/0", s("Protected")), ("/states/US-OK/0", s("Protected")), ("/claims", int(0)), ("/counts_shown", int(0))]),
            step("reliability", Expect::ok(), &[("/before_edition", s("Unreliable")), ("/after_edition", s("Reliable")), ("/later_rule_on_earlier_cell", int(271)), ("/infant", s("Unreliable")), ("/all_age", s("Reliable")), ("/infant_without_its_rule", int(728))]),
            step("export", Expect::ok(), &[("/ok", yes()), ("/enough_renders", yes()), ("/published_1_to_9", int(0)), ("/wrong_values", int(0)), ("/narrowed", int(0)), ("/rates_beside_withheld", int(0))]),
            step("neg-export-leak", Expect::ok().with_exit(8), &[("/ok", no()), ("/published_1_to_9", int(1))]),
            step("neg-export-complement", Expect::ok().with_exit(8), &[("/ok", no()), ("/published_1_to_9", int(0)), ("/narrowed", int(1))]),
            step("complement", Expect::ok(), &[("/each_alone_is_released", yes()), ("/second_view_joined", int(248)), ("/both_in_one_view", int(255)), ("/protected_cell_requested", int(255))]),
            step("coarse", Expect::ok(), &[("/only_the_total_is_shown", yes()), ("/missing_total_from_members", int(255))]),
            step("stale-clock", Expect::ok(), &[("/cube_end", s("2026-05-02")), ("/release", s("2026-07-09")), ("/silent_days", int(210)), ("/release_age_days", int(142))]),
            step("cli-lanes", Expect::ok(), &[("/data/demand/rows/0/lane", s(SOURCE.lane())), ("/data/demand/rows/0/state", s("Unknown")), ("/data/demand/rows/0/retained_vintages", s("3"))]),
            // The third release publishes only the first of the three Texas cohorts.
            step("cli-show", Expect::ok(), &[("/data/demand/matching_rows", s("1")), ("/data/demand/rows/0/support/slot", s("cohort-a")), ("/data/demand/rows/0/vintage", s("v3")), ("/data/demand/rows/0/state", s("Observed")), ("/data/claims/0/repr/lo", JsonValue::Float("100.0".into()))]),
            step("cli-stale-lanes", Expect::ok().with_exit(4), &[("/status", s("degraded")), ("/data/demand/freshness_state", s("Stale"))]),
            step("cli-stale-show", Expect::ok().with_exit(4), &[("/status", s("degraded")), ("/data/demand/freshness_state", s("Stale")), ("/data/demand/rows/0/support/geography", s("Ontario"))]),
            refuse("neg-small-count", 7, 255),
            refuse("neg-tampered", 8, 251),
            step("unchanged", Expect::ok(), &[("/captures_unchanged", yes())]),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const HEADER: &str = "render\ttable\tcell\tcount\trate\n";
    const TRUTH: &str = "table\tcell\tcount\n0\ta\t40\n0\tb\t55\n0\tp\t4\n0\ttotal\t99\n";

    fn audit(rows: [&str; 4]) -> ExportAudit {
        let body: String = ["a", "b", "p", TOTAL]
            .iter()
            .zip(rows)
            .enumerate()
            .map(|(i, (cell, count))| format!("{i}\t0\t{cell}\t{count}\twithheld\n"))
            .collect();
        audit_export(&format!("{HEADER}{body}"), TRUTH).unwrap()
    }

    #[test]
    fn a_withheld_number_is_found_anywhere_but_in_the_clock() {
        let clock = "2026-11-16T14:13:20Z";
        let shown = |answer: &str| numbers_shown(answer, clock, &["12", "11"]);
        assert_eq!(
            shown(r#"{"as_of":"2026-11-16T14:13:20Z","pin":"a11b12"}"#),
            0
        );
        assert_eq!(shown(r#"{"as_of":"2026-11-16T14:13:20Z","count":"11"}"#), 1);
        assert_eq!(shown(r#"{"count":11,"note":"down from 12, was 11"}"#), 3);
        // Only the time the answer was asked for is set aside.
        assert_eq!(shown(r#"{"as_of":"2026-11-17T14:13:20Z"}"#), 1);
    }

    #[test]
    fn the_outside_reader_finds_small_wrong_and_deducible_counts() {
        let safe = audit(["withheld", "withheld", "withheld", "99"]);
        assert_eq!(
            (safe.renders, safe.published, safe.withheld_small),
            (4, 1, 1)
        );
        assert_eq!(safe.small + safe.wrong + safe.narrowed + safe.rates, 0);
        assert_eq!(audit(["withheld", "55", "4", "withheld"]).small, 1);
        assert_eq!(audit(["41", "withheld", "withheld", "withheld"]).wrong, 1);
        // 99 - 40 - 55 leaves exactly 4 although no small number is printed.
        assert_eq!(audit(["40", "55", "withheld", "99"]).narrowed, 1);
        assert_eq!(audit(["40", "55", "withheld", "withheld"]).narrowed, 0);
        let rate = format!("{HEADER}0\t0\tp\twithheld\t4000\n");
        assert_eq!(audit_export(&rate, TRUTH).unwrap().rates, 1);
        assert!(audit_export(&rate.replace("0\t0\tp", "3\t0\tp"), TRUTH).is_err());
    }

    #[test]
    fn a_small_seeded_export_is_safe_and_its_planted_leaks_are_found() {
        let export = build_export(400).unwrap();
        assert!(
            export.refused > 0,
            "the random masks never met a protected cell"
        );
        let clean = audit_export(&export.text, &export.truth).unwrap();
        assert!(clean.renders >= 400 && clean.published > 0 && clean.withheld_small > 0);
        assert_eq!(clean.small + clean.wrong + clean.narrowed + clean.rates, 0);
        assert!(
            !export_report(&export.text, &export.truth).unwrap().0,
            "400 renders are not 10,000"
        );
        for (neighbours, expected) in [(false, (1, 0)), (true, (0, 1))] {
            let altered = leak(&export.text, &export.truth, neighbours).unwrap();
            let found = audit_export(&altered, &export.truth).unwrap();
            assert_eq!(found.small, expected.0);
            assert!(!neighbours || found.narrowed == expected.1);
        }
        assert_eq!(
            build_export(400).unwrap().text,
            export.text,
            "the export must be deterministic"
        );
    }

    #[test]
    fn library_phases_hold_without_a_binary() {
        for (ok, report) in [
            reliability().unwrap(),
            complement().unwrap(),
            coarse().unwrap(),
        ] {
            assert!(ok, "{report}");
        }
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let (ok, report) = stale_clock(repo).unwrap();
        assert!(ok, "{report}");
        assert_eq!(execute_in_sandbox(&["nope".into()], repo, repo, None).0, 2);
        let names: BTreeSet<String> = e2e_script()
            .steps
            .iter()
            .map(|step| step.name.clone())
            .collect();
        assert_eq!(names.len(), e2e_script().steps.len());
        assert!(names.iter().all(|name| USAGE.contains(name.as_str())));
    }
}
