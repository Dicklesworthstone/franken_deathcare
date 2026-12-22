//! `fdcare-lab --linked-reads-seed <dir>`: the Sim ledgers `e2e:m0-linked-reads` reads.
//!
//! `xtask` never links `fdcare-runtime`, so it files the synthetic captures itself and says in each
//! store's `plan.tsv` what happened, one tab-separated line per event in ledger order. This commits
//! those events and nothing else:
//!
//! - `partition WORLD TENANT`, only as the first line: whose history this is, when not the reader's;
//! - `forecast NAME LANE REGISTERED CUTOFF [STEM SLOT]` (Unix seconds): with a capture and a slot,
//!   the registration freezes the measurement that will settle it;
//! - `capture STEM RECORDED BOUND`: the content, terms, manifest and Tape entry of
//!   `captures/STEM.*`, recorded at the microsecond `RECORDED` give or take `BOUND`;
//! - `resolve NAME AT`: such a forecast settled from its capture (Unix seconds), by the code behind
//!   the operator's `forecast resolve`;
//! - `refused NAME CODE AT`: the same attempt, which has to be refused with `CODE` and write nothing;
//! - `case RECORDED BOUND`: a record in the case cell, which no source or forecast read is about.
//!
//! The identities of the registered forecasts go to the store's `forecasts.tsv`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use fdcare_core::ids::{Digest32, SourceId, TenantId, VintageRef, WorldKind};
use fdcare_core::rights::FreshnessState;
use fdcare_core::rights::vintage::SourceManifest;
use fdcare_core::time::DcInstant;
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::forecast::{
    CommittedForecast, ForecastDistribution, ForecastPurpose, ForecastRegistry, Principal,
    PrincipalKind,
};
use fdcare_ledger::ledger::{
    AppendRequest, CellId, CellMacKey, LedgerWriter, NoopTraceSink, RecordKind, RecordTime,
};
use fdcare_ledger::source_resolver::{
    SourceOutcomeDomain, SourceResolutionRefusal, SourceResolverBinding, SourceSnapshot,
    resolve_source_snapshot,
};
use fdcare_ledger::tape::{LaneId, LaneState, Section10Lane, SnapshotId, TapeEntry};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::WorldSelector;

use crate::forecast_register::{RecordSpec, make_record};

const WORLD: &str = "sim:W-linked-reads";
const TENANT: &str = "linked-reader";
const SIM: WorldKind = WorldKind::Sim;
const CLOCK: &str = "synthetic-source-clock";
/// The two categories of every forecast here part at 5,000 deaths, in millionths.
const CUTPOINT: i64 = 5_000_000_000;
/// What a settled forecast gave them. Uneven, so that its loss tells which one happened.
const CHANCES_PPM: [u32; 2] = [600_000, 400_000];

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn number<T: std::str::FromStr>(raw: &str) -> Result<T, String> {
    raw.parse()
        .map_err(|_| format!("the plan has no number at `{raw}`"))
}

/// The cells and keys of `keys.toml`, which `xtask` wrote for the reading side.
fn keys(root: &Path) -> Result<BTreeMap<CellId, CellMacKey>, String> {
    let text = fs::read_to_string(root.join("keys.toml")).map_err(err)?;
    text.lines()
        .map(|line| {
            let (cell, key) = line.split_once(" = ").ok_or("a key line has no value")?;
            let cell = match cell {
                "tape" => CellId::Tape,
                "forecast" => CellId::Forecast,
                "case" => CellId::Case,
                _ => return Err(format!("no cell is named {cell}")),
            };
            let key = Digest32::from_hex(key.trim_matches('"')).map_err(err)?;
            Ok((cell, CellMacKey::from_bytes(*key.as_bytes())))
        })
        .collect()
}

/// The Tape entry a manifest stands for.
fn entry(manifest: &SourceManifest) -> Result<TapeEntry, String> {
    let digest = manifest.digest().map_err(err)?;
    Ok(TapeEntry {
        source: SourceId::mint(manifest.source_slug().map_err(err)?).map_err(err)?,
        lane: LaneId::parse(&manifest.resolver_lane).map_err(err)?,
        vintage: VintageRef::mint(&format!("{}:{}", manifest.source_id, manifest.data_vintage))
            .map_err(err)?,
        population_vintage: manifest
            .pop_vintage
            .as_deref()
            .map(VintageRef::mint)
            .transpose()
            .map_err(err)?,
        snapshot: SnapshotId::parse(format!("source-{digest}")).map_err(err)?,
        manifest_digest: digest,
        content_digest: manifest.content_digest,
        terms_digest: manifest.terms_digest,
        captured: manifest.fetched,
        release_available_lo: manifest.release_available_lo,
        endpoint_url: manifest.endpoint_url.clone(),
        lane_state: if manifest.freshness == FreshnessState::Current {
            LaneState::Live
        } else {
            LaneState::Stale {
                since: manifest.fetched,
            }
        },
    })
}

/// One document of a filed capture.
fn document(root: &Path, stem: &str, kind: &str) -> Result<Vec<u8>, String> {
    fs::read(root.join("captures").join(format!("{stem}.{kind}"))).map_err(err)
}

fn manifest(root: &Path, stem: &str) -> Result<SourceManifest, String> {
    SourceManifest::decode_canonical(&document(root, stem, "manifest")?).map_err(err)
}

/// The capture that will settle a forecast, and which of its measurements.
struct Settlement {
    stem: String,
    binding: SourceResolverBinding,
}

struct Seeder {
    store: FilesystemStore,
    writers: BTreeMap<CellId, LedgerWriter>,
    forecasts: ForecastRegistry,
    registered: BTreeMap<String, CommittedForecast>,
    settlements: BTreeMap<String, Settlement>,
}

impl Seeder {
    /// The cell's writer, opened at its first record so that an unused cell stays empty.
    fn writer(&mut self, cell: CellId) -> Result<LedgerWriter, String> {
        match self.writers.remove(&cell) {
            Some(writer) => Ok(writer),
            None => {
                LedgerWriter::open(&mut self.store, SIM, cell, 1, &mut NoopTraceSink).map_err(err)
            }
        }
    }

    fn append(
        &mut self,
        cell: CellId,
        kind: RecordKind,
        body_bytes: Vec<u8>,
        deps: Vec<(CellId, u64)>,
        recorded: &RecordTime,
    ) -> Result<u64, String> {
        let mut writer = self.writer(cell)?;
        let request = AppendRequest {
            world: SIM,
            kind,
            body_bytes,
            deps,
            recorded: recorded.clone(),
            metadata: MetadataContract::non_personal(),
            expected_seq: None,
        };
        let committed = writer
            .append(&mut self.store, request, &mut NoopTraceSink)
            .map_err(err)?;
        self.writers.insert(cell, writer);
        Ok(committed.record.seq)
    }

    fn capture(&mut self, root: &Path, stem: &str, recorded: &RecordTime) -> Result<(), String> {
        let entry = entry(&manifest(root, stem)?)?;
        let held = RecordKind::ClaimCommit;
        let mut deps = Vec::new();
        for kind in ["content", "terms"] {
            let bytes = document(root, stem, kind)?;
            deps.push((
                CellId::Tape,
                self.append(CellId::Tape, held, bytes, vec![], recorded)?,
            ));
        }
        let bytes = document(root, stem, "manifest")?;
        let manifest = self.append(CellId::Tape, held, bytes, deps, recorded)?;
        let body = entry.to_canonical_bytes().map_err(err)?;
        let deps = vec![(CellId::Tape, manifest)];
        self.append(CellId::Tape, RecordKind::TapeEntry, body, deps, recorded)?;
        Ok(())
    }

    fn register(
        &mut self,
        name: &str,
        lane: &str,
        registered_secs: i64,
        cutoff_secs: i64,
        settled_by: Option<(&str, SourceManifest, &str)>,
    ) -> Result<(), String> {
        let baseline = "seasonal-naive";
        let mut record = make_record(RecordSpec {
            question: "q-deaths",
            slot: settled_by.as_ref().map_or(name, |(_, _, slot)| slot),
            author: Principal::new(PrincipalKind::Baseline, baseline).map_err(err)?,
            lane: Section10Lane::from_slug(lane).ok_or("the plan names an unknown lane")?,
            region: "US-TX",
            purpose: ForecastPurpose::Baseline {
                baseline_name: baseline.to_owned(),
            },
            cutoff_secs,
            registered_secs,
            required_baselines: vec![],
        })?;
        if let Some((stem, manifest, slot)) = settled_by {
            let binding = SourceResolverBinding {
                source_id: manifest.source_id,
                lane: manifest.resolver_lane,
                data_vintage: manifest.data_vintage,
                population_vintage: manifest.pop_vintage,
                adapter: manifest.adapter,
                terms_sha256: manifest.terms_sha256,
                question: record.question.as_str().to_owned(),
                slot: slot.to_owned(),
                measurand: record.measurand.as_str().to_owned(),
                region: record.segment.region.clone(),
                horizon_days: record.segment.horizon_days,
                outcome: SourceOutcomeDomain::Categorical {
                    cutpoints_microunits: vec![CUTPOINT],
                },
            };
            record.config_digest = binding.digest().map_err(err)?;
            record.distribution =
                ForecastDistribution::categorical_ppm(CHANCES_PPM.to_vec()).map_err(err)?;
            let stem = stem.to_owned();
            self.settlements
                .insert(name.to_owned(), Settlement { stem, binding });
        }
        let recorded = seconds(registered_secs)?;
        let mut writer = self.writer(CellId::Forecast)?;
        let committed = self
            .forecasts
            .register(
                &mut self.store,
                &mut writer,
                record,
                None,
                recorded,
                &mut NoopTraceSink,
            )
            .map_err(err)?;
        self.writers.insert(CellId::Forecast, writer);
        self.registered.insert(name.to_owned(), committed);
        Ok(())
    }

    /// Settle a forecast from its capture. The outer error is the seed's own, the inner one the
    /// ledger's refusal.
    fn settle(
        &mut self,
        root: &Path,
        name: &str,
        at: i64,
    ) -> Result<Result<(), SourceResolutionRefusal>, String> {
        let forecast = self.registered.get(name).ok_or("no such forecast")?;
        let id = forecast.forecast_id.clone();
        let settlement = self.settlements.remove(name);
        let Settlement { stem, binding } = settlement.ok_or("no capture settles this forecast")?;
        let [manifest, content, terms] =
            ["manifest", "content", "terms"].map(|kind| document(root, &stem, kind));
        let mut forecasts = self.writer(CellId::Forecast)?;
        let mut captures = self.writer(CellId::Tape)?;
        let settled = resolve_source_snapshot(
            &mut self.store,
            &mut forecasts,
            &mut captures,
            &id,
            &binding,
            SourceSnapshot {
                manifest: &manifest?,
                content: &content?,
                terms: &terms?,
            },
            DcInstant::from_secs(at).map_err(err)?,
            seconds(at)?,
            &mut NoopTraceSink,
        );
        self.writers.insert(CellId::Forecast, forecasts);
        self.writers.insert(CellId::Tape, captures);
        self.forecasts =
            ForecastRegistry::open(&mut self.store, SIM, &mut NoopTraceSink).map_err(err)?;
        Ok(settled.map(|_| ()))
    }

    fn resolve(&mut self, root: &Path, name: &str, at: i64) -> Result<(), String> {
        self.settle(root, name, at)?
            .map_err(|refusal| format!("{name}: {} {refusal}", refusal.code()))
    }

    fn refused(&mut self, root: &Path, name: &str, code: u16, at: i64) -> Result<(), String> {
        let heads = |seeder: &Self| -> Vec<_> {
            let writers = seeder.writers.iter();
            writers
                .map(|(cell, w)| (*cell, w.committed_head()))
                .collect()
        };
        let before = heads(self);
        let Err(refusal) = self.settle(root, name, at)? else {
            return Err(format!(
                "{name} was settled, though {code} had to refuse it"
            ));
        };
        if refusal.code() != code {
            return Err(format!("{name}: {} {refusal}, not {code}", refusal.code()));
        }
        if heads(self) != before {
            return Err(format!("the refused settlement of {name} wrote records"));
        }
        Ok(())
    }
}

fn time(recorded: &str, bound: &str) -> Result<RecordTime, String> {
    RecordTime::new(number(recorded)?, CLOCK, number(bound)?).map_err(err)
}

fn seconds(at: i64) -> Result<RecordTime, String> {
    RecordTime::new(DcInstant::from_secs(at).map_err(err)?.as_micros(), CLOCK, 0).map_err(err)
}

fn provision(root: &Path, home: &Path) -> Result<(), String> {
    let plan = fs::read_to_string(home.join("plan.tsv")).map_err(err)?;
    let (mut world, mut tenant, mut events) = (WORLD, TENANT, plan.as_str());
    if let Some((first, rest)) = plan.split_once('\n')
        && let ["partition", other_world, other_tenant] = first.split('\t').collect::<Vec<_>>()[..]
    {
        (world, tenant, events) = (other_world, other_tenant, rest);
    }
    let world = WorldSelector::parse(world).map_err(err)?.world().clone();
    let identity = StoreIdentity::new(world, TenantId::mint(tenant).map_err(err)?);
    let mut seeder = Seeder {
        store: FilesystemStore::create(&home.join("ledger"), identity, keys(root)?).map_err(err)?,
        writers: BTreeMap::new(),
        forecasts: ForecastRegistry::new(SIM),
        registered: BTreeMap::new(),
        settlements: BTreeMap::new(),
    };
    for line in events.lines() {
        match line.split('\t').collect::<Vec<_>>()[..] {
            ["forecast", name, lane, registered, cutoff] => {
                seeder.register(name, lane, number(registered)?, number(cutoff)?, None)?;
            }
            ["forecast", name, lane, registered, cutoff, stem, slot] => {
                let by = Some((stem, manifest(root, stem)?, slot));
                seeder.register(name, lane, number(registered)?, number(cutoff)?, by)?;
            }
            ["capture", stem, recorded, bound] => {
                seeder.capture(root, stem, &time(recorded, bound)?)?;
            }
            ["resolve", name, at] => seeder.resolve(root, name, number(at)?)?,
            ["refused", name, code, at] => {
                seeder.refused(root, name, number(code)?, number(at)?)?;
            }
            ["case", recorded, bound] => {
                let body = b"unrelated synthetic case record".to_vec();
                let at = time(recorded, bound)?;
                seeder.append(CellId::Case, RecordKind::Witness, body, vec![], &at)?;
            }
            _ => return Err(format!("the plan has an unknown event: {line}")),
        }
    }
    let Seeder {
        mut store,
        writers,
        registered,
        ..
    } = seeder;
    for writer in writers.into_values() {
        writer.close(&mut store).map_err(err)?;
    }
    let names: String = registered
        .iter()
        .map(|(name, forecast)| format!("{name}\t{}\n", forecast.forecast_id.as_str()))
        .collect();
    fs::write(home.join("forecasts.tsv"), names).map_err(err)
}

fn seed(root: &Path) -> Result<usize, String> {
    let mut homes = Vec::new();
    for entry in fs::read_dir(root).map_err(err)? {
        let path = entry.map_err(err)?.path();
        if path.join("plan.tsv").is_file() {
            homes.push(path);
        }
    }
    homes.sort();
    for home in &homes {
        provision(root, home).map_err(|e| format!("{}: {e}", home.display()))?;
    }
    Ok(homes.len())
}

pub fn run(args: &[String]) -> i32 {
    let [dir] = args else {
        eprintln!("Usage: fdcare-lab --linked-reads-seed <dir>");
        return 2;
    };
    match seed(Path::new(dir)) {
        Ok(stores) => {
            println!("{{\"ok\":true,\"stores\":{stores}}}");
            0
        }
        Err(e) => {
            eprintln!("linked-reads seed failed: {e}");
            5
        }
    }
}
