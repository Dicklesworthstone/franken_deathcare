//! What `check-crossings` is tried on: `crossings-fixture`, `e2e:m0-crossings` and the unit tests.
//!
//! `seed` has the compiled `fdcare-ingest` capture its fixture snapshots and write both atlas layers
//! from rows written here by hand. The OpenStreetMap snapshot is laid down by this file, because the
//! binary has no command that captures one. Every other phase copies the seeded folder and changes
//! one thing. Where the change would show at the nearest digest, the files around it get digests and
//! names that fit, so that the refusal has to come from what the file says.
//!
//! All sites, claims and coordinates are made up.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::rights::assetbase::{
    ArtifactProvenance, AssetbaseCatalog, AssetbaseCore, CatalogSource, SiteKindTag, read_core_rows,
};
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion, SourceManifest};
use fdcare_core::rights::{AccessState, FreshnessState, LicenceLane, SourceRights};
use fdcare_core::time::{CivilDate, DcInstant};

use super::{CORE_LINEAGE, FOLDERS, ODBL_LINEAGE, STAGING, execute_subcommand as check_crossings};
use crate::day1_manifest::rewrite_cross_header;
use crate::demand::{tree_digest, write};
use crate::e2e::log::{JsonValue, parse_json};
use crate::e2e::run::resolve_or_build_fdcare_ingest_bin;
use crate::e2e::{Expect, RefusalCode, Script, Step};
use crate::wonder_lane::{invoke_ingest, json_str};

const DIR: &str = "crossings";
const SEED: u64 = 104;
const HEADER: &str =
    "record,site_id,kind,location_claim,operator_claim,attribute,claim,source_id,source_vintage";
/// Source and data vintage, as the binary's fixture capture has them.
const PRICES: (&str, &str) = ("2.04", "2026-10");
const FILINGS: (&str, &str) = ("7.02", "9M-2026-EX99.1");
const OSM: (&str, &str) = ("4.03", "synthetic-osm-2026");
const CLAIMS: [&str; 4] = ["location-17", "capacity-17", "location-42", "operator-42"];

/// One change to a sound set of crossings, and the refusal it must meet.
const CASES: [(&str, u16); 30] = [
    ("crossing-internal-source-as-core", 265),
    ("crossing-row-changed", 251),
    ("crossing-rights-forged", 251),
    ("crossing-lineage-forged", 251),
    ("crossing-row-twice", 251),
    ("crossing-unknown-source", 250),
    ("crossing-other-producer", 514),
    ("snapshot-changed", 251),
    ("snapshot-gone", 250),
    ("core-rows-changed", 235),
    ("core-manifest-changed", 235),
    ("core-other-producer", 514),
    ("core-column-order", 251),
    ("core-other-vintage", 252),
    ("core-site-twice", 701),
    ("core-lane-relabelled", 265),
    ("core-osm-identifier", 254),
    ("core-osm-source-relabelled", 253),
    ("core-osm-source-listed", 253),
    ("core-source-unlisted", 250),
    ("core-part-gone", 250),
    ("core-parts-reordered", 251),
    ("core-lineage-gone", 266),
    ("core-lineage-of-another", 266),
    ("odbl-lineage-changed", 235),
    ("odbl-core-gone", 250),
    ("odbl-foreign-site", 254),
    ("odbl-file-in-core", 517),
    ("core-rows-linked", 517),
    ("later-kind", 517),
];
const USAGE: &str =
    "Usage: xtask crossings-fixture <seed|accepted|values|interrupted|unchanged|CASE>\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn claim(name: &str) -> String {
    Digest32::blake3(name.as_bytes()).to_hex()
}

fn rows() -> String {
    let [at_17, capacity, at_42, operator] = CLAIMS.map(claim);
    let ((prices, month), (filings, quarter)) = (PRICES, FILINGS);
    format!(
        "{HEADER}\n\
         site,SiteId:17,Cemetery,{at_17},,,,{prices},{month}\n\
         attribute,SiteId:17,,,,capacity,{capacity},{filings},{quarter}\n\
         site,SiteId:42,Combination:FuneralEstablishment+Crematory,{at_42},{operator},,,{filings},{quarter}\n"
    )
}

fn geometry() -> String {
    let (source, vintage) = OSM;
    format!(
        "{{\"site_id\":\"SiteId:17\",\"source_id\":\"{source}\",\"source_vintage\":\"{vintage}\",\"feature\":\"Way\",\"osm_id\":123,\"latitude_e7\":300000000,\"longitude_e7\":-970000000}}\n"
    )
}

/// A synthetic snapshot of one source, with the bytes it pins.
fn snapshot((source, vintage): (&str, &str)) -> Result<(SourceManifest, Vec<u8>), String> {
    let bytes = format!("synthetic snapshot of {source}; no publisher bytes").into_bytes();
    let terms = b"synthetic terms";
    let content = Digest32::blake3(&bytes);
    let (lane, rights) = if source == OSM.0 {
        let attribution = Digest32::blake3(b"synthetic attribution");
        (
            LicenceLane::OdblT1Sa,
            SourceRights::odbl_t1_sa(content, Digest32::blake3(terms), attribution),
        )
    } else {
        (
            LicenceLane::CoreT0T1,
            SourceRights::public_core(content, Digest32::blake3(terms)),
        )
    };
    let manifest = SourceManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: source.to_owned(),
        tape_lane: "crossings-synthetic".to_owned(),
        domain: "US".to_owned(),
        lane,
        pull_date_utc: CivilDate::new(2026, 12, 1).map_err(err)?,
        fetched: DcInstant::from_micros(1_796_083_200_000_000),
        data_vintage: vintage.to_owned(),
        pop_vintage: None,
        cas_blake3: content,
        content_sha256: Sha256::digest(&bytes),
        terms_sha256: Sha256::digest(terms),
        rights,
        edition: None,
        access: AccessState::BulkDownload,
        acquisition: None,
        pii_stripped_attestation: None,
        freshness: FreshnessState::Current,
        capture_status: CaptureStatus::Fixture {
            fixture_id: format!("crossings-{source}"),
            byte_len: bytes.len() as u64,
        },
    };
    Ok((manifest, bytes))
}

fn line(manifest: &SourceManifest) -> String {
    format!("{}\n", manifest.to_canonical_json())
}

/// Store a snapshot where the ingest closure keeps its own.
fn store(dir: &Path, manifest: &SourceManifest, bytes: &[u8]) -> Result<(), String> {
    let content = manifest.cas_blake3.to_hex();
    let store = dir.join("store");
    write(
        &store.join(format!("cas/blake3/{}/{content}", &content[..2])),
        bytes,
    )?;
    write(
        &store.join(format!(
            "manifests/{}/{}.jsonl",
            manifest.source_id,
            manifest.canonical_digest().to_hex()
        )),
        line(manifest).as_bytes(),
    )
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn manifests(path: &Path) -> Result<Vec<SourceManifest>, String> {
    read(path)?
        .lines()
        .map(|line| SourceManifest::from_json_line(line).map_err(|e| e.detail))
        .collect()
}

fn catalog(path: &Path) -> Result<AssetbaseCatalog, String> {
    let sources = manifests(path)?
        .iter()
        .map(CatalogSource::from_snapshot)
        .collect::<Result<_, _>>()
        .map_err(err)?;
    AssetbaseCatalog::new(sources).map_err(err)
}

/// Put an artifact where the writer would, under the digests of its own bytes.
fn publish(dir: &Path, content: (&str, &str), manifest: &[u8], rows: &[u8]) -> Result<(), String> {
    let (folder, extension) = content;
    let atlas = dir.join("atlas");
    let lane = folder.split('/').next().unwrap_or_default();
    let name = |bytes: &[u8]| Digest32::blake3(bytes).to_hex();
    write(
        &atlas.join(format!("{folder}/{}.{extension}", name(rows))),
        rows,
    )?;
    write(
        &atlas.join(format!("{lane}/manifests/{}.json", name(manifest))),
        manifest,
    )
}

/// The same, with the lineage node the writer files beside the artifact.
fn file(
    dir: &Path,
    content: (&str, &str),
    manifest: &[u8],
    rows: &[u8],
    provenance: &ArtifactProvenance,
) -> Result<(), String> {
    publish(dir, content, manifest, rows)?;
    let lane = content.0.split('/').next().unwrap_or_default();
    let node = provenance.lineage();
    write(
        &dir.join(format!("atlas/{lane}/lineage/{}.bin", node.digest())),
        &node.to_canonical_bytes(),
    )
}

/// Seed `dir` with what the compiled binary writes, and return the producer it names.
fn seed(dir: &Path, repo_root: &Path) -> Result<String, String> {
    let bin = resolve_or_build_fdcare_ingest_bin(repo_root)?;
    let text = |path: PathBuf| {
        path.to_str()
            .map(str::to_owned)
            .ok_or_else(|| "a path is not UTF-8".to_owned())
    };
    let registry = text(repo_root.join("registries/sources.toml"))?;
    let place = |name: &str| text(dir.join(name));
    let ingest = |args: &[&str]| -> Result<JsonValue, String> {
        let (code, out, why) = invoke_ingest(&bin, args)?;
        if code != 0 {
            return Err(format!("{} exited {code}: {out}{why}", args[0]));
        }
        parse_json(out.trim()).map_err(err)
    };
    let (store_dir, out) = (place("store")?, place("atlas")?);
    ingest(&[
        "snapshot-fixture",
        "--out",
        &store_dir,
        "--sources",
        &registry,
    ])?;
    let crossing = read(&dir.join("store/day1_fixture_manifest.jsonl"))?;
    write(&dir.join("crossing.jsonl"), crossing.as_bytes())?;
    let core: String = crossing
        .lines()
        .skip(1)
        .filter(|row| {
            SourceManifest::from_json_line(row)
                .is_ok_and(|row| [PRICES.0, FILINGS.0].contains(&row.source_id.as_str()))
        })
        .map(|row| format!("{row}\n"))
        .collect();
    write(&dir.join("core.jsonl"), core.as_bytes())?;
    let (osm, bytes) = snapshot(OSM)?;
    store(dir, &osm, &bytes)?;
    write(&dir.join("osm.jsonl"), line(&osm).as_bytes())?;
    write(&dir.join("rows.csv"), rows().as_bytes())?;
    write(&dir.join("geometry.jsonl"), geometry().as_bytes())?;

    let (core_list, core_rows) = (place("core.jsonl")?, place("rows.csv")?);
    let core_access = format!("{}=BulkDownload,{}=BulkDownload", PRICES.0, FILINGS.0);
    let written = ingest(&[
        "assetbase",
        "--root",
        &store_dir,
        "--sources",
        &registry,
        "--manifests",
        &core_list,
        "--access",
        &core_access,
        "--rows",
        &core_rows,
        "--out",
        &out,
    ])?;
    let digest = json_str(&written, "artifact_digest").ok_or("assetbase names no artifact")?;
    ingest(&[
        "assetbase-odbl",
        "--root",
        &store_dir,
        "--sources",
        &registry,
        "--manifests",
        &place("osm.jsonl")?,
        "--access",
        &format!("{}=BulkDownload", OSM.0),
        "--rows",
        &place("geometry.jsonl")?,
        "--core",
        digest,
        "--core-manifests",
        &core_list,
        "--core-access",
        &core_access,
        "--out",
        &out,
    ])?;
    Ok(json_str(&written, "producer")
        .unwrap_or_default()
        .to_owned())
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(err)?;
    for entry in fs::read_dir(from).map_err(err)? {
        let path = entry.map_err(err)?.path();
        let to = to.join(path.file_name().ok_or("an unnamed entry")?);
        if path.is_dir() {
            copy(&path, &to)?;
        } else {
            // The bytes and not the mode: stored files may be read-only.
            write(&to, &fs::read(&path).map_err(err)?)?;
        }
    }
    Ok(())
}

/// The one file of a folder.
fn only(folder: &Path) -> Result<PathBuf, String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))? {
        let path = entry.map_err(err)?.path();
        if path.is_file() {
            files.push(path);
        }
    }
    match <[PathBuf; 1]>::try_from(files) {
        Ok([file]) => Ok(file),
        Err(files) => Err(format!("{} holds {}", folder.display(), files.len())),
    }
}

/// Move a file out of what the command is shown, and say where it went.
fn aside(dir: &Path, path: &Path) -> Result<PathBuf, String> {
    let away = dir.join("aside");
    fs::create_dir_all(&away).map_err(err)?;
    let to = away.join(path.file_name().ok_or("an unnamed file")?);
    fs::rename(path, &to).map_err(err)?;
    Ok(to)
}

fn swap(text: &str, from: &str, to: &str) -> Result<String, String> {
    if text.contains(from) {
        Ok(text.replacen(from, to, 1))
    } else {
        Err(format!("nothing to replace: {from:?}"))
    }
}

/// Change the rows or the manifest of a lane's artifact, and make every digest and name fit again.
fn reseal(
    dir: &Path,
    content: (&str, &str),
    rows: impl Fn(&str) -> Result<String, String>,
    manifest: impl Fn(&str) -> Result<String, String>,
) -> Result<(), String> {
    let atlas = dir.join("atlas");
    let lane = content.0.split('/').next().unwrap_or_default();
    let old_rows = only(&atlas.join(content.0))?;
    let old_manifest = only(&atlas.join(lane).join("manifests"))?;
    let before = read(&old_rows)?;
    let after = rows(&before)?;
    let sealed = swap(
        &manifest(&read(&old_manifest)?)?,
        &Digest32::blake3(before.as_bytes()).to_hex(),
        &Digest32::blake3(after.as_bytes()).to_hex(),
    )?;
    aside(dir, &old_rows)?;
    aside(dir, &old_manifest)?;
    publish(dir, content, sealed.as_bytes(), after.as_bytes())
}

/// Change the rows of the sealed crossing and seal it again.
fn reseal_crossing(
    dir: &Path,
    change: impl Fn(&mut Vec<String>) -> Result<(), String>,
) -> Result<(), String> {
    let path = dir.join("crossing.jsonl");
    let text = read(&path)?;
    let mut lines = text.lines().map(str::to_owned);
    let header = lines.next().ok_or("an empty crossing")?;
    let mut rows: Vec<String> = lines.collect();
    change(&mut rows)?;
    let header = rewrite_cross_header(&header, &rows)?;
    write(&path, format!("{header}\n{}\n", rows.join("\n")).as_bytes())
}

/// A digest the crossing's contract states.
fn stated(text: &str, field: &str) -> Result<String, String> {
    let header = parse_json(text.lines().next().unwrap_or_default()).map_err(err)?;
    header
        .as_object()
        .and_then(|header| json_str(header.get("contract")?, field))
        .map(str::to_owned)
        .ok_or_else(|| format!("the header states no {field}"))
}

/// Put another digest in place of one the crossing's contract states.
fn restate(dir: &Path, field: &str, digest: &str) -> Result<(), String> {
    let path = dir.join("crossing.jsonl");
    let text = read(&path)?;
    let stated = stated(&text, field)?;
    let forged = swap(
        &text,
        &format!("\"{field}\":\"{stated}\""),
        &format!("\"{field}\":\"{digest}\""),
    )?;
    write(&path, forged.as_bytes())
}

/// Write the last two columns of the core rows the other way round, header included.
fn swap_columns(text: &str) -> Result<String, String> {
    text.lines()
        .map(|line| match line.rsplitn(3, ',').collect::<Vec<_>>()[..] {
            [last, before, rest] => Ok(format!("{rest},{last},{before}\n")),
            _ => Err("a row of fewer than three columns".to_owned()),
        })
        .collect()
}

/// Make the one change of `case` in `dir`.
fn change(case: &str, dir: &Path) -> Result<(), String> {
    let (core, odbl) = (FOLDERS[0], FOLDERS[2]);
    let same = |text: &str| Ok(text.to_owned());
    let atlas = dir.join("atlas");
    let core_list = dir.join("core.jsonl");
    let prices = || -> Result<SourceManifest, String> {
        manifests(&core_list)?
            .into_iter()
            .find(|manifest| manifest.source_id == PRICES.0)
            .ok_or_else(|| "no price snapshot".to_owned())
    };
    let stored = || -> Result<PathBuf, String> {
        let content = prices()?.cas_blake3.to_hex();
        Ok(dir.join(format!("store/cas/blake3/{}/{content}", &content[..2])))
    };
    // Seal the same rows again over whatever the list now holds.
    let rebuild = |producer| -> Result<(), String> {
        let sources = catalog(&core_list)?;
        let sites = read_core_rows(rows().as_bytes(), &sources).map_err(err)?;
        let built = AssetbaseCore::build(sites, &sources, producer).map_err(err)?;
        aside(dir, &only(&atlas.join("core/manifests"))?)?;
        file(
            dir,
            core,
            &built.manifest_bytes(),
            built.content(),
            built.provenance(),
        )
    };
    // Beside the core, the same two sites as a vintage in two parts.
    let divide = || -> Result<AssetbaseCore, String> {
        let sources = catalog(&core_list)?;
        let producer = stated(&read(&dir.join("crossing.jsonl"))?, "producer")?;
        let producer = Digest32::from_hex(&producer).map_err(err)?;
        let parts = read_core_rows(rows().as_bytes(), &sources)
            .map_err(err)?
            .into_iter()
            .map(|site| AssetbaseCore::build(vec![site], &sources, producer))
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        let list = AssetbaseCore::join(parts, &sources).map_err(err)?;
        for part in list.parts() {
            file(
                dir,
                core,
                &part.manifest_bytes(),
                part.content(),
                part.provenance(),
            )?;
        }
        file(
            dir,
            core,
            &list.manifest_bytes(),
            list.content(),
            list.provenance(),
        )?;
        Ok(list)
    };
    let edit =
        |path: &Path, from: &str, to: &str| write(path, swap(&read(path)?, from, to)?.as_bytes());
    match case {
        "crossing-row-changed" => edit(
            &dir.join("crossing.jsonl"),
            &format!("\"data_vintage\":\"{}\"", PRICES.1),
            "\"data_vintage\":\"2026-11\"",
        ),
        "crossing-rights-forged" => restate(dir, "rights", &claim("other rights")),
        "crossing-lineage-forged" => restate(dir, "lineage", &claim("another lineage")),
        "crossing-other-producer" => restate(dir, "producer", &claim("another build")),
        "crossing-row-twice" => reseal_crossing(dir, |rows| {
            let row = rows.last().ok_or("no rows")?.clone();
            rows.push(row);
            Ok(())
        }),
        "crossing-unknown-source" => reseal_crossing(dir, |rows| {
            let row = rows.last_mut().ok_or("no rows")?;
            *row = swap(
                row,
                &format!("\"source_id\":\"{}\"", FILINGS.0),
                "\"source_id\":\"99.99\"",
            )?;
            Ok(())
        }),
        // Stored and sealed without a fault, but the registry has this source as T2.
        "crossing-internal-source-as-core" => {
            let (texas, bytes) = snapshot(("3.03", "synthetic-2026"))?;
            store(dir, &texas, &bytes)?;
            reseal_crossing(dir, |rows| {
                rows.push(texas.to_canonical_json());
                Ok(())
            })
        }
        "snapshot-changed" => {
            let path = stored()?;
            let mut bytes = fs::read(&path).map_err(err)?;
            *bytes.first_mut().ok_or("an empty snapshot")? ^= 1;
            write(&path, &bytes)
        }
        "snapshot-gone" => aside(dir, &stored()?).map(drop),
        "core-rows-changed" => edit(&only(&atlas.join(core.0))?, "Cemetery", "Crematory"),
        "core-manifest-changed" => edit(
            &only(&atlas.join("core/manifests"))?,
            "\"row_count\":2",
            "\"row_count\":3",
        ),
        "core-other-producer" => rebuild(Digest32::blake3(b"another build")),
        "core-osm-source-listed" => {
            let list = format!("{}{}", read(&core_list)?, read(&dir.join("osm.jsonl"))?);
            write(&core_list, list.as_bytes())?;
            let producer = stated(&read(&dir.join("crossing.jsonl"))?, "producer")?;
            rebuild(Digest32::from_hex(&producer).map_err(err)?)
        }
        "core-column-order" => reseal(dir, core, swap_columns, same),
        "core-other-vintage" => reseal(
            dir,
            core,
            |rows| swap(rows, &format!(",{}\n", PRICES.1), ",2026-09\n"),
            same,
        ),
        "core-site-twice" => reseal(
            dir,
            core,
            |rows| {
                let site = rows.lines().nth(1).ok_or("no rows")?;
                Ok(format!("{rows}{site}\n"))
            },
            same,
        ),
        "core-lane-relabelled" => reseal(dir, core, same, |manifest| {
            swap(
                manifest,
                &format!("\"lane\":\"{}\"", LicenceLane::CoreT0T1.as_str()),
                &format!("\"lane\":\"{}\"", LicenceLane::OdblT1Sa.as_str()),
            )
        }),
        "core-osm-identifier" => {
            reseal(dir, core, |rows| swap(rows, ",capacity,", ",osm_id,"), same)
        }
        "core-osm-source-relabelled" => {
            // The list itself carries the false label, with a stored snapshot that agrees with it.
            let (mut osm, bytes) = snapshot(OSM)?;
            osm.lane = LicenceLane::CoreT0T1;
            osm.rights = SourceRights::public_core(osm.cas_blake3, Digest32::blake3(b"terms"));
            store(dir, &osm, &bytes)?;
            let list = format!("{}{}", read(&core_list)?, line(&osm));
            write(&core_list, list.as_bytes())
        }
        "core-source-unlisted" => write(&core_list, line(&prices()?).as_bytes()),
        "core-in-parts" => divide().map(drop),
        "core-part-gone" => {
            let part = divide()?.parts()[1].digest();
            aside(dir, &atlas.join(format!("core/manifests/{part}.json"))).map(drop)
        }
        // Another list, naming the same parts the wrong way round.
        "core-parts-reordered" => {
            let list = divide()?;
            let text = String::from_utf8(list.content().to_vec()).map_err(err)?;
            let [header, first, second] = text.lines().collect::<Vec<_>>()[..] else {
                return Err("the list does not name two parts".to_owned());
            };
            let turned = format!("{header}\n{second}\n{first}\n");
            let manifest = swap(
                &String::from_utf8(list.manifest_bytes()).map_err(err)?,
                &Digest32::blake3(text.as_bytes()).to_hex(),
                &Digest32::blake3(turned.as_bytes()).to_hex(),
            )?;
            publish(dir, core, manifest.as_bytes(), turned.as_bytes())
        }
        "core-lineage-gone" => aside(dir, &only(&atlas.join(CORE_LINEAGE))?).map(drop),
        // A sound node, under its own digest, in the place of the one that is missing.
        "core-lineage-of-another" => {
            aside(dir, &only(&atlas.join(CORE_LINEAGE))?)?;
            let other = only(&atlas.join(ODBL_LINEAGE))?;
            let name = other.file_name().ok_or("an unnamed file")?;
            write(
                &atlas.join(CORE_LINEAGE).join(name),
                &fs::read(&other).map_err(err)?,
            )
        }
        "odbl-lineage-changed" => {
            let path = only(&atlas.join(ODBL_LINEAGE))?;
            let mut bytes = fs::read(&path).map_err(err)?;
            *bytes.last_mut().ok_or("an empty node")? ^= 1;
            write(&path, &bytes)
        }
        "odbl-core-gone" => aside(dir, &only(&atlas.join("core/manifests"))?).map(drop),
        "odbl-foreign-site" => reseal(dir, odbl, |rows| swap(rows, "SiteId:17", "SiteId:99"), same),
        "odbl-file-in-core" => {
            let layer = only(&atlas.join(odbl.0))?;
            let name = layer.file_name().ok_or("an unnamed file")?;
            write(
                &atlas.join(core.0).join(name),
                &fs::read(&layer).map_err(err)?,
            )
        }
        "core-rows-linked" => {
            let path = only(&atlas.join(core.0))?;
            link(&aside(dir, &path)?, &path)
        }
        "later-kind" => write(&atlas.join("cards/card.json"), b"{}\n"),
        // A write that stopped halfway leaves this, and a retry finishes it.
        "interrupted" => {
            aside(dir, &only(&atlas.join("odbl/manifests"))?)?;
            write(&atlas.join(odbl.0).join(STAGING).join("partial"), b"{")
        }
        _ => Err(format!("unknown phase '{case}'")),
    }
}

#[cfg(unix)]
fn link(from: &Path, to: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(from, to).map_err(err)
}

#[cfg(not(unix))]
fn link(_: &Path, _: &Path) -> Result<(), String> {
    Err("this system has no symbolic links to test".to_owned())
}

/// The command as a person would type it.
fn arguments(dir: &Path) -> Result<Vec<String>, String> {
    let named = [
        ("--store", "store"),
        ("--crossing", "crossing.jsonl"),
        ("--atlas", "atlas"),
        ("--catalog", "core.jsonl"),
        ("--catalog", "osm.jsonl"),
    ];
    let mut args = Vec::new();
    for (flag, name) in named {
        let path = dir.join(name);
        args.push(flag.to_owned());
        args.push(path.to_str().ok_or("a path is not UTF-8")?.to_owned());
    }
    args.push("--json".to_owned());
    Ok(args)
}

/// The sites of the seeded core in words, each claim by the name its digest was made from.
fn sites(dir: &Path) -> Result<String, String> {
    let named: BTreeMap<String, &str> = CLAIMS.iter().map(|name| (claim(name), *name)).collect();
    let name = |digest: Digest32| {
        named
            .get(&digest.to_hex())
            .copied()
            .unwrap_or("an unknown claim")
    };
    let manifest = fs::read(only(&dir.join("atlas/core/manifests"))?).map_err(err)?;
    let rows = fs::read(only(&dir.join("atlas/core/csv"))?).map_err(err)?;
    let core = AssetbaseCore::open(
        &manifest,
        Digest32::blake3(&manifest),
        &rows,
        &catalog(&dir.join("core.jsonl"))?,
    )
    .map_err(err)?;
    let sites = core.sites().iter().map(|site| {
        let kind = match &site.kind {
            SiteKindTag::Combination(kinds) => kinds
                .iter()
                .map(SiteKindTag::as_str)
                .collect::<Vec<_>>()
                .join(" and "),
            kind => kind.as_str().to_owned(),
        };
        let claims: Vec<&str> = std::iter::once(&site.loc)
            .chain(&site.operator)
            .chain(site.attrs.values().map(|attribute| &attribute.claim))
            .map(|claim| name(claim.as_digest()))
            .collect();
        format!("{kind}: {}", claims.join(", "))
    });
    Ok(sites.collect::<Vec<_>>().join("; "))
}

fn run(phase: &str, sandbox: &Path, repo_root: &Path) -> Result<(i32, String, String), String> {
    let base = sandbox.join(DIR);
    let (seeded, digest) = (base.join("seed"), base.join("seed.digest"));
    let ok = |body: String| Ok((0, format!("{{{body}}}\n"), String::new()));
    match phase {
        "seed" => {
            let producer = seed(&seeded, repo_root)?;
            write(&digest, tree_digest(&seeded)?.as_bytes())?;
            ok(format!(
                "\"ok\":true,\"producer\":\"{producer}\",\"provenance\":\"Sim\""
            ))
        }
        "accepted" => Ok(check_crossings(&arguments(&seeded)?, repo_root)),
        "values" => ok(format!("\"sites\":\"{}\"", sites(&seeded)?)),
        "unchanged" => ok(format!(
            "\"unchanged\":{}",
            tree_digest(&seeded)? == read(&digest)?
        )),
        case if case == "interrupted" || CASES.iter().any(|(name, _)| *name == case) => {
            let dir = base.join(case);
            copy(&seeded, &dir)?;
            change(case, &dir)?;
            Ok(check_crossings(&arguments(&dir)?, repo_root))
        }
        other => Ok((
            2,
            String::new(),
            format!("FDCARE-REF-346: unknown phase '{other}'\n{USAGE}"),
        )),
    }
}

/// Phase entry point used by the shared harness.
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
) -> (i32, String, String) {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    world_dir
        .canonicalize()
        .map_err(err)
        .and_then(|root| run(phase, &root, repo_root))
        .unwrap_or_else(|e| (5, String::new(), format!("crossings fixture failed: {e}\n")))
}

/// CLI entry point for `xtask crossings-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/crossings-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (
            5,
            String::new(),
            format!("crossings fixture sandbox: {e}\n"),
        );
    }
    execute_in_sandbox(args, &world_dir, repo_root)
}

const SITES: &str = "Cemetery: location-17, capacity-17; FuneralEstablishment and Crematory: location-42, operator-42";

/// `e2e:m0-crossings`: what the admitted build wrote opens; every changed copy refuses.
#[must_use]
pub fn e2e_script() -> Script {
    let argv = |line: &str| {
        line.split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let phase = |name: &str, expect: Expect, fields: &[(&str, JsonValue)]| {
        let expect = fields
            .iter()
            .try_fold(expect, |expect, (path, value)| {
                expect.with_json_path(path, value.clone())
            })
            .expect("crossings expectation");
        Step::new(
            name,
            argv(&format!("xtask crossings-fixture {name}")),
            expect,
        )
    };
    let yes = || JsonValue::Bool(true);
    let n = |value: i128| JsonValue::Int(value);
    let mut steps = vec![
        Step::new(
            "airlock",
            argv("xtask check-airlock --inputs-only"),
            Expect::ok(),
        ),
        Step::new("closure", argv("xtask check-closure"), Expect::ok()),
        phase("seed", Expect::ok(), &[("/ok", yes())]),
        phase(
            "accepted",
            Expect::ok(),
            &[
                ("/ok", yes()),
                ("/snapshots/rows", n(4)),
                ("/snapshots/missing", n(0)),
                ("/atlas/cores/0/rows", n(2)),
                ("/atlas/cores/0/sources", n(2)),
                ("/atlas/odbl/0/rows", n(1)),
                ("/atlas/odbl/0/sources", n(1)),
                ("/atlas/unreferenced", n(0)),
                ("/atlas/unfinished", n(0)),
            ],
        ),
        phase("values", Expect::ok(), &[("/sites", JsonValue::str(SITES))]),
        phase(
            "interrupted",
            Expect::ok(),
            &[
                ("/ok", yes()),
                // The rows and the lineage node, both without the manifest that names them.
                ("/atlas/unreferenced", n(2)),
                ("/atlas/unfinished", n(1)),
            ],
        ),
    ];
    steps.extend(CASES.iter().map(|(case, code)| {
        let exit = RefusalCatalog::embedded_m0()
            .exit_for_code(*code)
            .expect("a registered refusal")
            .as_i32();
        phase(
            case,
            Expect::ok()
                .with_exit(exit)
                .with_refusal(RefusalCode::from_u16(*code)),
            &[("/ok", JsonValue::Bool(false))],
        )
    }));
    steps.push(phase("unchanged", Expect::ok(), &[("/unchanged", yes())]));
    Script {
        name: "m0-crossings".to_owned(),
        description: "The compiled ingest binary captures snapshots and writes both atlas layers; main opens them against the airlock row and the source registry. Thirty copies, each with one change and otherwise fitting digests, refuse by their own code".to_owned(),
        world_id: "sim-m0-crossings-001".to_owned(),
        seed: SEED,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use fdcare_core::registry::SourceRow;
    use fdcare_core::rights::assetbase::{AssetbaseOdbl, read_odbl_rows};

    use super::super::{Opened, Refusal, open, parse, registered_sources};
    use super::*;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .canonicalize()
            .unwrap()
    }

    /// The same files as [`seed`] writes, from the shared codec instead of the binary.
    fn bench(name: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = repo().join("target/test-runs").join(format!(
            "crossings-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let mut lines = Vec::new();
        for source in [PRICES, FILINGS, OSM] {
            let (manifest, bytes) = snapshot(source).unwrap();
            store(&dir, &manifest, &bytes).unwrap();
            lines.push(line(&manifest));
        }
        write(&dir.join("core.jsonl"), lines[..2].concat().as_bytes()).unwrap();
        write(&dir.join("osm.jsonl"), lines[2].as_bytes()).unwrap();

        // The header of a recorded crossing, sealed again over these rows.
        let recorded = read(&repo().join("data/snapshots/week1/week1_manifest.jsonl")).unwrap();
        write(&dir.join("crossing.jsonl"), recorded.as_bytes()).unwrap();
        reseal_crossing(&dir, |rows| {
            *rows = lines[..2]
                .iter()
                .map(|row| row.trim_end().to_owned())
                .collect();
            Ok(())
        })
        .unwrap();
        restate(&dir, "producer", &producer().to_hex()).unwrap();

        let sources = catalog(&dir.join("core.jsonl")).unwrap();
        let sites = read_core_rows(rows().as_bytes(), &sources).unwrap();
        let core = AssetbaseCore::build(sites, &sources, producer()).unwrap();
        file(
            &dir,
            FOLDERS[0],
            &core.manifest_bytes(),
            core.content(),
            core.provenance(),
        )
        .unwrap();
        let osm = catalog(&dir.join("osm.jsonl")).unwrap();
        let points = read_odbl_rows(geometry().as_bytes()).unwrap();
        let layer = AssetbaseOdbl::build(&core, points, &osm, producer()).unwrap();
        file(
            &dir,
            FOLDERS[2],
            &layer.manifest_bytes(),
            layer.content(),
            layer.provenance(),
        )
        .unwrap();
        dir
    }

    fn producer() -> Digest32 {
        Digest32::blake3(b"the admitted build")
    }

    fn sources() -> Vec<SourceRow> {
        registered_sources(&repo()).unwrap()
    }

    fn check(dir: &Path) -> Result<Opened, Refusal> {
        let (request, _, _) = parse(&arguments(dir).unwrap()).unwrap();
        open(&request, producer(), &sources())
    }

    #[test]
    fn a_sound_set_opens_with_its_rows() {
        let dir = bench("sound");
        let opened = check(&dir).unwrap();
        assert_eq!(opened.snapshots, Some((2, 0)));
        let atlas = opened.atlas.unwrap();
        let ([core], [layer]) = (&atlas.cores[..], &atlas.odbl[..]) else {
            panic!("{atlas:?}")
        };
        assert_eq!((core.rows, core.sources, core.core), (2, 2, None));
        assert_eq!(
            (layer.rows, layer.sources, layer.core),
            (1, 1, Some(core.digest))
        );
        assert_eq!((atlas.unreferenced, atlas.unfinished), (0, 0));
        assert_eq!(sites(&dir).unwrap(), SITES);
    }

    #[test]
    fn each_changed_copy_refuses_by_its_own_code() {
        let sound = bench("cases");
        let base = sound.with_extension("copies");
        for (case, code) in CASES {
            let dir = base.join(case);
            copy(&sound, &dir).unwrap();
            change(case, &dir).unwrap();
            match check(&dir) {
                Err(refusal) => assert_eq!(refusal.code, code, "{case}: {refusal:?}"),
                Ok(opened) => panic!("{case} opened: {opened:?}"),
            }
        }
        assert!(check(&sound).is_ok(), "the cases changed their original");
    }

    #[test]
    fn a_vintage_in_parts_opens_whole() {
        let dir = bench("parts");
        change("core-in-parts", &dir).unwrap();
        let mut atlas = check(&dir).unwrap().atlas.unwrap();
        atlas.cores.sort_by_key(|core| core.rows);
        // Its two parts, the list of them, and the single core that was there before.
        let rows: Vec<usize> = atlas.cores.iter().map(|core| core.rows).collect();
        assert_eq!(rows, [1, 1, 2, 2]);
        assert_eq!((atlas.unreferenced, atlas.unfinished), (0, 0));
    }

    /// A crash leaves rows and a lineage node without a manifest, and a file never given a name.
    /// None is a crossing, and none blocks the ones that are.
    #[test]
    fn an_interrupted_write_is_counted_and_not_opened() {
        let dir = bench("interrupted");
        change("interrupted", &dir).unwrap();
        let atlas = check(&dir).unwrap().atlas.unwrap();
        assert_eq!((atlas.cores.len(), atlas.odbl.len()), (1, 0));
        assert_eq!((atlas.unreferenced, atlas.unfinished), (2, 1));

        // The content is still held to its name.
        let content = only(&dir.join("atlas/odbl/jsonl")).unwrap();
        write(&content, b"{}\n").unwrap();
        assert_eq!(check(&dir).unwrap_err().code, 235);
    }

    #[test]
    fn the_command_line_names_what_it_opens() {
        let read = |line: &str| {
            let args: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
            parse(&args)
        };
        assert!(read("--store s --crossing c").is_some());
        assert!(read("--store s --atlas a --catalog x --catalog y --json").is_some());
        for wrong in [
            "--store s",
            "--crossing c",
            "--store s --atlas a",
            "--store s --crossing c --catalog x",
            "--store s --store t --crossing c",
            "--store --crossing c",
            "--store s --crossing c --producer p",
            "--store s --crossing c --json --json",
        ] {
            assert!(read(wrong).is_none(), "{wrong}");
        }
    }
}
