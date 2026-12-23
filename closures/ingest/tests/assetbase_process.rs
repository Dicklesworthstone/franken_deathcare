//! The executable writes the atlas crossings main reads, and refuses everything it cannot check
//! (BD-043). Rows are written by hand here, so the shared encoder does not supply its own answers.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256, SiteId, SourceId};
use fdcare_core::rights::assetbase::{
    ArtifactProvenance, AssetbaseCore, AssetbaseOdbl, SiteKindTag,
};
use fdcare_core::rights::source_manifest::wire::parse_json;
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion, SourceManifest};
use fdcare_core::rights::{
    AccessState, FreshnessState, LicenceLane, LineageNode, OdblClass, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_ingest::assetbase_core::{AtlasWriterContext, CoreArtifact};
use fdcare_ingest::producer::closure_digest;
use fdcare_ingest::snapshot::{SnapshotStore, SourceCatalog};

const HEADER: &str =
    "record,site_id,kind,location_claim,operator_claim,attribute,claim,source_id,source_vintage";
const CORE: [&str; 2] = ["4.01", "2.04"];
const OSM: &str = "4.03";
const ACCESS: &str = "4.01=BulkDownload,2.04=BulkDownload";

fn registry() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../registries/sources.toml")
}

fn claim(name: &str) -> String {
    Digest32::blake3(name.as_bytes()).to_hex()
}

fn source_bytes(id: &str) -> Vec<u8> {
    format!("synthetic atlas source {id}; no publisher bytes").into_bytes()
}

fn manifest(id: &str) -> SourceManifest {
    let bytes = source_bytes(id);
    let terms = b"synthetic terms";
    let content = Digest32::blake3(&bytes);
    let (lane, rights) = if id == OSM {
        (
            LicenceLane::OdblT1Sa,
            SourceRights::odbl_t1_sa(
                content,
                Digest32::blake3(terms),
                Digest32::blake3(b"attribution"),
            ),
        )
    } else {
        (
            LicenceLane::CoreT0T1,
            SourceRights::public_core(content, Digest32::blake3(terms)),
        )
    };
    SourceManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: id.into(),
        tape_lane: "atlas-synthetic".into(),
        domain: "US".into(),
        lane,
        pull_date_utc: CivilDate::new(2026, 12, 1).unwrap(),
        fetched: DcInstant::from_micros(1_796_083_200_000_000),
        data_vintage: "synthetic-2026".into(),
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
            fixture_id: format!("atlas-{id}"),
            byte_len: bytes.len() as u64,
        },
    }
}

/// One store holding all three captures, and the input files beside it.
struct Bench {
    dir: PathBuf,
}

impl Bench {
    fn new(label: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-runs")
            .join(format!("assetbase-{label}-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        // The store accepts no link anywhere on its path.
        let dir = dir.canonicalize().unwrap();
        let bench = Self { dir };
        let catalog = SourceCatalog::load_from_path(&registry()).unwrap();
        let store = bench.store();
        for id in [CORE[0], CORE[1], OSM] {
            store
                .admit_snapshot(
                    &manifest(id),
                    Some(&source_bytes(id)),
                    Some(&catalog),
                    false,
                )
                .unwrap();
        }
        bench.put("core.jsonl", &lines(&CORE));
        bench.put("osm.jsonl", &lines(&[OSM]));
        bench.put("rows.csv", &rows());
        bench.put("geometry.jsonl", &geometry(17));
        bench
    }

    fn store(&self) -> SnapshotStore {
        SnapshotStore::open(self.dir.join("store")).unwrap()
    }

    fn put(&self, name: &str, text: &str) {
        fs::write(self.dir.join(name), text).unwrap();
    }

    fn text(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_owned()
    }

    fn core_args(&self) -> BTreeMap<&'static str, String> {
        BTreeMap::from([
            ("--root", self.text("store")),
            ("--sources", registry().to_str().unwrap().to_owned()),
            ("--manifests", self.text("core.jsonl")),
            ("--access", ACCESS.to_owned()),
            ("--rows", self.text("rows.csv")),
            ("--out", self.text("atlas")),
        ])
    }

    fn osm_args(&self, core: &str) -> BTreeMap<&'static str, String> {
        let mut args = self.core_args();
        args.insert("--manifests", self.text("osm.jsonl"));
        args.insert("--access", format!("{OSM}=BulkDownload"));
        args.insert("--rows", self.text("geometry.jsonl"));
        args.insert("--core", core.to_owned());
        args.insert("--core-manifests", self.text("core.jsonl"));
        args.insert("--core-access", ACCESS.to_owned());
        args
    }

    /// Every file published under the atlas root with its bytes: a writer's `.pending` staging links,
    /// left behind once their file is linked into place, are not published files.
    fn published(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for entry in fs::read_dir(dir).into_iter().flatten() {
                let path = entry.unwrap().path();
                if path.file_name().is_some_and(|name| name == ".pending") {
                    continue;
                }
                if path.is_dir() {
                    walk(&path, out);
                } else {
                    out.insert(path.clone(), fs::read(path).unwrap());
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.dir.join("atlas"), &mut out);
        out
    }
}

fn lines(ids: &[&str]) -> String {
    ids.iter()
        .map(|id| format!("{}\n", manifest(id).to_canonical_json()))
        .collect()
}

fn rows() -> String {
    format!(
        "{HEADER}\n\
         site,SiteId:17,Cemetery,{},,,,4.01,synthetic-2026\n\
         attribute,SiteId:17,,,,capacity,{},2.04,synthetic-2026\n\
         site,SiteId:42,Combination:FuneralEstablishment+Crematory,{},{},,,2.04,synthetic-2026\n",
        claim("location-17"),
        claim("capacity-17"),
        claim("location-42"),
        claim("operator-42"),
    )
}

fn geometry(site: u64) -> String {
    format!(
        "{{\"site_id\":\"SiteId:{site}\",\"source_id\":\"{OSM}\",\"source_vintage\":\"synthetic-2026\",\"feature\":\"Way\",\"osm_id\":123,\"latitude_e7\":300000000,\"longitude_e7\":-970000000}}\n"
    )
}

struct Answer {
    exit: Option<i32>,
    text: String,
}

impl Answer {
    fn field(&self, name: &str) -> String {
        let value =
            parse_json(self.text.trim_end()).unwrap_or_else(|e| panic!("{e}: {}", self.text));
        let value = value.as_object().unwrap().get(name).unwrap();
        value
            .as_str()
            .map_or_else(|| format!("{value:?}"), str::to_owned)
    }

    fn refused(&self) -> (u16, Option<i32>) {
        let code = self.field("refusal_code");
        let code = code.strip_prefix("FDCARE-REF-").unwrap();
        assert!(!self.field("refusal_fix").is_empty() && !self.field("detail").is_empty());
        (code.parse().unwrap(), self.exit)
    }
}

fn run(command: &str, args: &BTreeMap<&'static str, String>) -> Answer {
    let out = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"))
        .arg(command)
        .args(args.iter().flat_map(|(flag, value)| [*flag, value]))
        .env_clear()
        .output()
        .unwrap();
    Answer {
        exit: out.status.code(),
        text: String::from_utf8(out.stdout).unwrap(),
    }
}

#[test]
fn both_layers_are_published_once_and_read_back_as_written() {
    let bench = Bench::new("publish");
    let core = run("assetbase", &bench.core_args());
    assert_eq!(core.exit, Some(0), "{}", core.text);
    assert_eq!(core.field("lane"), "core");
    assert_eq!(core.field("producer"), closure_digest().to_hex());
    let artifact = core.field("artifact_digest");
    let atlas = bench.dir.join("atlas");
    let manifest_bytes = fs::read(atlas.join(core.field("manifest_path"))).unwrap();
    let content = fs::read(atlas.join(core.field("content_path"))).unwrap();
    assert_eq!(Digest32::blake3(&manifest_bytes).to_hex(), artifact);
    assert_eq!(String::from_utf8(content.clone()).unwrap(), rows());
    assert!(
        !atlas.join("odbl").exists(),
        "the core command wrote a second store"
    );

    // Read back with a catalog built from the store, as main builds its own.
    let store = bench.store();
    let registry = SourceCatalog::load_from_path(&registry()).unwrap();
    let access: BTreeMap<_, _> = [CORE[0], CORE[1], OSM]
        .map(|id| (SourceId::mint(id).unwrap(), AccessState::BulkDownload))
        .into();
    let catalog = |ids: &[&str]| {
        let manifests: Vec<_> = ids.iter().map(|id| manifest(id)).collect();
        AtlasWriterContext {
            snapshots: &store,
            catalog: &registry,
            catalog_access: &access,
            manifests: &manifests,
            producer: closure_digest(),
        }
        .verified_catalog()
        .unwrap()
    };
    let opened = AssetbaseCore::open(
        &manifest_bytes,
        Digest32::from_hex(&artifact).unwrap(),
        &content,
        &catalog(&CORE),
    )
    .unwrap();
    assert_eq!(opened.contract().producer, closure_digest());
    // The node its contract names is there to be read, and it is the one these rows call for.
    let recorded = |lane: &str, provenance: &ArtifactProvenance| {
        let name = format!("atlas/{lane}/lineage/{}.bin", provenance.lineage().digest());
        let node = LineageNode::decode_canonical(&fs::read(bench.dir.join(name)).unwrap()).unwrap();
        provenance.check_recorded(Some(&node)).unwrap()
    };
    assert_eq!(recorded("core", opened.provenance()), OdblClass::NotDerived);
    let [first, second] = opened.sites() else {
        panic!("two sites")
    };
    assert_eq!(
        (first.id, &first.kind),
        (SiteId::mint(17), &SiteKindTag::Cemetery)
    );
    assert_eq!(
        first.attrs["capacity"].claim.as_digest().to_hex(),
        claim("capacity-17")
    );
    assert_eq!(first.attrs["capacity"].source.as_str(), "2.04");
    assert_eq!(second.id, SiteId::mint(42));
    assert_eq!(
        second.operator.unwrap().as_digest().to_hex(),
        claim("operator-42")
    );

    let before = bench.published();
    assert_eq!(run("assetbase", &bench.core_args()).text, core.text);
    assert_eq!(bench.published(), before, "a second run changed a file");

    let osm = run("assetbase-odbl", &bench.osm_args(&artifact));
    assert_eq!(osm.exit, Some(0), "{}", osm.text);
    assert_eq!(osm.field("core_digest"), artifact);
    assert!(osm.field("content_path").starts_with("odbl/"));
    let layer = AssetbaseOdbl::open(
        &fs::read(atlas.join(osm.field("manifest_path"))).unwrap(),
        Digest32::from_hex(&osm.field("artifact_digest")).unwrap(),
        &fs::read(atlas.join(osm.field("content_path"))).unwrap(),
        &catalog(&[OSM]),
        &opened,
    )
    .unwrap();
    assert_eq!(layer.by_site()[0].1.osm_id, 123);
    assert_eq!(
        recorded("odbl", layer.provenance()),
        OdblClass::DerivativeDatabase
    );
    for (path, bytes) in before {
        assert_eq!(fs::read(&path).unwrap(), bytes, "{}", path.display());
        assert!(!String::from_utf8_lossy(&bytes).contains("osm_id"));
    }
}

/// One site past the bound of one artifact, in two files, with the rows out of order between them.
#[test]
fn a_vintage_too_large_for_one_artifact_is_published_in_parts() {
    let bench = Bench::new("parts");
    let numbers: Vec<String> = (1..=100_001_u64)
        .map(|site| {
            let claim = claim(&format!("location-{site}"));
            format!("site,SiteId:{site},Cemetery,{claim},,,,4.01,synthetic-2026\n")
        })
        .collect();
    let (low, high) = numbers.split_at(40_000);
    bench.put("high.csv", &format!("{HEADER}\n{}", high.concat()));
    bench.put("low.csv", &format!("{HEADER}\n{}", low.concat()));
    let publish = |files: &[&str]| {
        let mut args = bench.core_args();
        args.remove("--rows");
        let mut line = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
        line.arg("assetbase").env_clear();
        line.args(args.iter().flat_map(|(flag, value)| [*flag, value]));
        for file in files {
            line.args(["--rows", &bench.text(file)]);
        }
        let out = line.output().unwrap();
        Answer {
            exit: out.status.code(),
            text: String::from_utf8(out.stdout).unwrap(),
        }
    };
    assert_eq!(publish(&[]).exit, Some(2), "no rows at all");
    assert_eq!(publish(&["low.csv", "low.csv"]).refused(), (701, Some(3)));
    // A file cut down to its header, or past one artifact's bounds, is not half of a vintage.
    bench.put("empty.csv", &format!("{HEADER}\n"));
    bench.put("both.csv", &format!("{HEADER}\n{}", numbers.concat()));
    for (files, detail) in [
        (["low.csv", "empty.csv"], "names no site"),
        (["low.csv", "both.csv"], "more than 100,000 sites"),
    ] {
        let answer = publish(&files);
        assert_eq!(answer.refused().0, 251, "{}", answer.text);
        assert!(answer.field("detail").contains(detail), "{}", answer.text);
    }
    assert!(bench.published().is_empty());

    let list = publish(&["high.csv", "low.csv"]);
    assert_eq!(list.exit, Some(0), "{}", list.text);
    let line = parse_json(list.text.trim_end()).unwrap();
    let number = |name: &str| line.as_object().unwrap().get(name).unwrap().as_i64();
    assert_eq!(
        (number("row_count"), number("parts")),
        (Some(100_001), Some(2))
    );
    let content = fs::read(bench.dir.join("atlas").join(list.field("content_path"))).unwrap();
    let content = String::from_utf8(content).unwrap();
    let [header, first, last] = content.lines().collect::<Vec<_>>()[..] else {
        panic!("{content}")
    };
    assert_eq!(header, "part_manifest,site_rows");
    assert!(
        first.ends_with(",100000") && last.ends_with(",1"),
        "{content}"
    );
    assert_eq!(bench.published().len(), 9, "three files for each artifact");
    assert_eq!(
        publish(&["low.csv", "high.csv"]).text,
        list.text,
        "the order of files shows"
    );

    // Something else where the list belongs: the parts stay, and the same command completes them.
    let place = bench.dir.join("atlas").join(list.field("manifest_path"));
    let sealed = fs::read(&place).unwrap();
    fs::write(&place, "not the list").unwrap();
    let blocked = publish(&["high.csv", "low.csv"]);
    assert_eq!(blocked.refused().0, 235, "{}", blocked.text);
    assert_eq!(bench.published().len(), 9);
    fs::remove_file(&place).unwrap();
    assert_eq!(publish(&["high.csv", "low.csv"]).text, list.text);
    assert_eq!(fs::read(&place).unwrap(), sealed);

    // An OpenStreetMap layer names the list, and finds its site in the second part.
    bench.put("geometry.jsonl", &geometry(100_001));
    let artifact = list.field("artifact_digest");
    let osm = run("assetbase-odbl", &bench.osm_args(&artifact));
    assert_eq!(osm.exit, Some(0), "{}", osm.text);
    assert_eq!(osm.field("core_digest"), artifact);
    let part = last.split_once(',').unwrap().0;
    let part = bench.dir.join(format!("atlas/core/manifests/{part}.json"));
    fs::remove_file(part).unwrap();
    let osm = run("assetbase-odbl", &bench.osm_args(&artifact));
    assert_eq!(osm.refused(), (250, Some(3)), "{}", osm.text);
}

#[test]
fn a_changed_input_refuses_with_its_own_code_and_publishes_nothing() {
    type Change = fn(&Bench, &mut BTreeMap<&'static str, String>);
    let cases: [(&str, (u16, i32), Change); 16] = [
        ("access differs from the capture", (265, 7), |_, args| {
            args.insert(
                "--access",
                ACCESS.replacen("BulkDownload", "PublicOnRequest", 1),
            );
        }),
        ("access left out", (265, 7), |_, args| {
            args.insert("--access", "4.01=BulkDownload".into());
        }),
        (
            "access for a source that is not here",
            (250, 3),
            |_, args| {
                args.insert("--access", format!("{ACCESS},2.01=BulkDownload"));
            },
        ),
        ("another vintage", (252, 3), |bench, _| {
            bench.put(
                "rows.csv",
                &rows().replace(",4.01,synthetic-2026", ",4.01,synthetic-2025"),
            );
        }),
        ("one site twice", (701, 3), |bench, _| {
            bench.put("rows.csv", &rows().replace("SiteId:42", "SiteId:17"));
        }),
        ("a claim that is all zeros", (251, 8), |bench, _| {
            bench.put(
                "rows.csv",
                &rows().replace(&claim("location-17"), &"0".repeat(64)),
            );
        }),
        ("an OSM id as an attribute", (254, 7), |bench, _| {
            bench.put("rows.csv", &rows().replace(",capacity,", ",osm_id,"));
        }),
        ("a source without a manifest", (250, 3), |bench, _| {
            bench.put("rows.csv", &rows().replace(",4.01,", ",2.01,"));
        }),
        ("OpenStreetMap rows in the core", (253, 7), |bench, args| {
            bench.put("core.jsonl", &lines(&[CORE[0], CORE[1], OSM]));
            args.insert("--access", format!("{ACCESS},{OSM}=BulkDownload"));
            bench.put("rows.csv", &rows().replace(",4.01,", &format!(",{OSM},")));
        }),
        // Main reads no core sealed over such a list, although no row uses the source.
        (
            "an OpenStreetMap source listed for the core",
            (253, 7),
            |bench, args| {
                bench.put("core.jsonl", &lines(&[CORE[0], CORE[1], OSM]));
                args.insert("--access", format!("{ACCESS},{OSM}=BulkDownload"));
            },
        ),
        ("a manifest line with a space", (251, 8), |bench, _| {
            bench.put("core.jsonl", &format!(" {}", lines(&CORE)));
        }),
        ("the same source twice", (235, 8), |bench, _| {
            bench.put("core.jsonl", &lines(&[CORE[0], CORE[1], CORE[0]]));
        }),
        (
            "a manifest the store does not hold",
            (235, 8),
            |bench, _| {
                let mut other = manifest(CORE[0]);
                other.data_vintage = "synthetic-2027".into();
                bench.put(
                    "core.jsonl",
                    &format!("{}\n{}", other.to_canonical_json(), lines(&[CORE[1]])),
                );
            },
        ),
        ("one stored source byte", (251, 8), |bench, _| {
            let path = bench.store().cas_blob_path(manifest(CORE[0]).cas_blake3);
            let mut bytes = fs::read(&path).unwrap();
            bytes[0] ^= 1;
            // Published blobs are read-only and shared by link, so replace this one.
            fs::remove_file(&path).unwrap();
            fs::write(&path, bytes).unwrap();
        }),
        ("a store that is not there", (250, 3), |bench, args| {
            args.insert("--root", bench.text("nowhere"));
        }),
        ("rows that are not there", (250, 3), |bench, args| {
            args.insert("--rows", bench.text("nothing.csv"));
        }),
    ];
    for (what, (code, exit), change) in cases {
        let bench = Bench::new("refuse");
        let mut args = bench.core_args();
        change(&bench, &mut args);
        let answer = run("assetbase", &args);
        assert_eq!(
            answer.refused(),
            (code, Some(exit)),
            "{what}: {}",
            answer.text
        );
        assert!(bench.published().is_empty(), "{what} published a file");
        assert!(!bench.dir.join("nowhere").exists(), "a store was created");
    }
}

/// A refusal has to name what is wrong, and its fix has to be about that.
#[test]
fn a_refusal_says_which_input_to_correct() {
    let bench = Bench::new("words");
    let refused = |args: &BTreeMap<&'static str, String>, code, names: &str, fix: &str| {
        let answer = run("assetbase", args);
        assert_eq!(answer.refused().0, code, "{}", answer.text);
        assert!(answer.field("detail").contains(names), "{}", answer.text);
        assert!(answer.field("refusal_fix").contains(fix), "{}", answer.text);
    };
    let changed = |flag, value| {
        let mut args = bench.core_args();
        args.insert(flag, value);
        args
    };
    bench.put("short.csv", &rows().replacen(",,,,4.01", ",4.01", 1));
    refused(
        &changed("--rows", bench.text("short.csv")),
        251,
        "--rows",
        "detail",
    );
    refused(
        &changed("--rows", bench.text("none.csv")),
        250,
        "--rows",
        "input",
    );
    refused(
        &changed("--manifests", bench.text("none.jsonl")),
        250,
        "--manifests",
        "input",
    );
    let mut other = manifest(CORE[0]);
    other.data_vintage = "synthetic-2027".into();
    bench.put(
        "uncaptured.jsonl",
        &format!("{}\n{}", other.to_canonical_json(), lines(&[CORE[1]])),
    );
    refused(
        &changed("--manifests", bench.text("uncaptured.jsonl")),
        235,
        "no such snapshot",
        "capture a missing one",
    );
    #[cfg(unix)]
    {
        fs::create_dir(bench.dir.join("real")).unwrap();
        std::os::unix::fs::symlink(bench.dir.join("real"), bench.dir.join("link")).unwrap();
        refused(
            &changed("--out", bench.text("link/atlas")),
            235,
            "output folder",
            "--out",
        );
        assert!(
            fs::read_dir(bench.dir.join("real"))
                .unwrap()
                .next()
                .is_none()
        );
    }
    assert!(bench.published().is_empty());
}

#[test]
fn the_openstreetmap_layer_joins_only_the_core_this_build_wrote() {
    let bench = Bench::new("join");
    let core = run("assetbase", &bench.core_args());
    let artifact = core.field("artifact_digest");

    // A valid core another build signed: the same rows and sources under another producer.
    let store = bench.store();
    let registry = SourceCatalog::load_from_path(&registry()).unwrap();
    let access: BTreeMap<_, _> = CORE
        .map(|id| (SourceId::mint(id).unwrap(), AccessState::BulkDownload))
        .into();
    let manifests = CORE.map(manifest);
    let context = AtlasWriterContext {
        snapshots: &store,
        catalog: &registry,
        catalog_access: &access,
        manifests: &manifests,
        producer: Digest32::blake3(b"another build"),
    };
    let sites = fdcare_core::rights::assetbase::read_core_rows(
        rows().as_bytes(),
        &context.verified_catalog().unwrap(),
    )
    .unwrap();
    let foreign = CoreArtifact::build(sites, &context)
        .unwrap()
        .write(&bench.dir.join("atlas"))
        .unwrap()
        .artifact_digest
        .to_hex();
    assert_ne!(foreign, artifact);

    let before = bench.published();
    let refused = |args: &BTreeMap<&'static str, String>| run("assetbase-odbl", args).refused();
    assert_eq!(refused(&bench.osm_args(&foreign)), (514, Some(8)));
    assert_eq!(refused(&bench.osm_args(&claim("no core"))), (250, Some(3)));
    bench.put("geometry.jsonl", &geometry(999));
    assert_eq!(refused(&bench.osm_args(&artifact)), (254, Some(7)));
    bench.put("geometry.jsonl", &geometry(17));
    assert_eq!(bench.published(), before);

    let path = bench
        .dir
        .join("atlas/core/manifests")
        .join(format!("{artifact}.json"));
    let changed = fs::read_to_string(&path).unwrap().replacen('1', "2", 1);
    fs::remove_file(&path).unwrap();
    fs::write(&path, changed).unwrap();
    assert_eq!(refused(&bench.osm_args(&artifact)), (235, Some(8)));
    assert!(!bench.dir.join("atlas/odbl").exists());
}

#[test]
fn an_incomplete_command_line_is_a_usage_error() {
    let bench = Bench::new("usage");
    for (flag, value) in [
        ("--rows", None),
        ("--access", None),
        ("--access", Some("4.01")),
        ("--access", Some("4.01=Public")),
        ("--access", Some("4.01=BulkDownload,4.01=BulkDownload")),
    ] {
        let mut args = bench.core_args();
        match value {
            Some(value) => args.insert(flag, value.to_owned()),
            None => args.remove(flag),
        };
        let answer = run("assetbase", &args);
        assert_eq!(
            (answer.exit, answer.text.as_str()),
            (Some(2), ""),
            "{flag} {value:?}"
        );
    }
    assert_eq!(run("assetbase-odbl", &bench.core_args()).exit, Some(2));
    assert!(bench.published().is_empty());
}
