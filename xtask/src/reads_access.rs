//! `e2e:m0-reads-access` (bead 1.77, BD-228): who may have what the M0 reads show, and what it was
//! made from.
//!
//! The atlas, demand and law fixtures seed their own parts of one sandbox, and their phases are used
//! as they are. The phases here follow the command a census prints to the rights of the core it
//! counted, read the share-alike layer beside that core, and break the recorded lineage in copies of
//! the artifacts. What an answer should name is taken from the files on disk: the source lists, the
//! bytes of the lineage nodes and the pins the seed wrote.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::ids::{Digest32, PolicyRef};
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::registry::{TomlDocument, TomlValue, parse_toml};
use fdcare_core::rights::source_manifest::SourceManifest;
use fdcare_core::rights::{AccessState, TermsStatus};

use crate::atlas::{self, OBSERVED, Reader, answer, at, text, verdict};
use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step};
use crate::wp09::{answered, list, only};

const RIGHTS: [&str; 3] = ["data", "sources", "rights"];
/// The second before the atlas sources were captured.
const TOO_EARLY: &str = "1699999999";
const USAGE: &str = "Usage: xtask reads-access-fixture <core|layer|layer-to-an-agent|neg-release|neg-node-gone|neg-node-changed|neg-node-of-another|neg-relabelled|neg-forbidden-source|neg-unconfirmed-terms|matrix-cells|core-to-an-agent|neg-early|neg-undeclared>\n";

type Output = (i32, String, String);

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// `(source, vintage, manifest digest, access)` of every snapshot a list of sources names.
type Snapshots = BTreeSet<[String; 4]>;

fn listed(path: &Path) -> Result<Snapshots, String> {
    fs::read_to_string(path)
        .map_err(err)?
        .lines()
        .map(|line| {
            let manifest = SourceManifest::from_json_line(line).map_err(|e| e.detail)?;
            Ok([
                manifest.source_id.clone(),
                manifest.data_vintage.clone(),
                manifest.canonical_digest().to_hex(),
                manifest.access.as_str().to_owned(),
            ])
        })
        .collect()
}

fn shown_sources(answer: &JsonValue) -> Result<Snapshots, String> {
    list(answer, &["data", "sources", "source_manifests"])?
        .iter()
        .map(|row| {
            let field = |name: &str| text(row, &[name]);
            Ok([
                field("source_id")?,
                field("data_vintage")?,
                field("manifest_digest")?,
                field("access")?,
            ])
        })
        .collect()
}

/// The digest of the one lineage node on file in `lane`, if it stands under its own digest.
fn node_on_file(lane: &Path) -> Result<String, String> {
    let mut names = Vec::new();
    for entry in fs::read_dir(lane.join("lineage")).map_err(err)? {
        names.push(entry.map_err(err)?.path());
    }
    let [path] = &names[..] else {
        return Err(format!("{} lineage nodes, not 1", names.len()));
    };
    let digest = Digest32::blake3(&fs::read(path).map_err(err)?).to_hex();
    if path.file_stem().and_then(|stem| stem.to_str()) == Some(digest.as_str()) {
        Ok(digest)
    } else {
        Err("the lineage node does not stand under its own digest".into())
    }
}

/// The command an answer offers for `verb`, as it would be typed.
fn offered(answer: &JsonValue, verb: &str) -> Result<Vec<String>, String> {
    let actions = list(answer, &["next_actions"])?;
    let command = actions
        .iter()
        .filter_map(|action| at(action, &["command"]))
        .find(|command| text(command, &["verb"]).is_ok_and(|named| named == verb))
        .ok_or_else(|| format!("no `{verb}` is offered"))?;
    let mut words: Vec<String> = verb.split(' ').map(str::to_owned).collect();
    for word in list(command, &["argv"])? {
        words.push(word.as_str().ok_or("an argument is not text")?.to_owned());
    }
    Ok(words)
}

struct Asks<'a>(Reader<'a>);

impl Asks<'_> {
    fn artifacts(&self) -> PathBuf {
        self.0.dir.join("artifacts")
    }

    /// The artifact whose pin the seed wrote to `file`, as `data rights show` names it.
    fn artifact(&self, file: &str) -> Result<String, String> {
        let pin = fs::read_to_string(self.0.dir.join(file)).map_err(err)?;
        Ok(format!("atlas:{}", pin.trim()))
    }

    fn rights(&self, artifact: &str, sink: &[&str]) -> Result<Output, String> {
        let mut args = vec!["data", "rights", "show", "--artifact", artifact];
        args.extend_from_slice(sink);
        self.0.read(&args, OBSERVED)
    }

    fn follow(&self, words: &[String]) -> Result<Output, String> {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        self.0.read(&words, OBSERVED)
    }

    /// The rights of the core in another tree of artifacts.
    fn rights_in(&self, artifacts: &Path) -> Result<Output, String> {
        let artifact = self.artifact("manifest.txt")?;
        let args = ["data", "rights", "show", "--artifact", &artifact];
        let mut command = self.0.command(&args, OBSERVED)?;
        answer(command.env("FDCARE_ATLAS_ROOT", artifacts))
    }

    /// The answer to `args` over the core's list of sources, the first one changed by `edit`.
    fn relisted(
        &self,
        case: &str,
        args: &[&str],
        edit: impl FnOnce(&mut SourceManifest),
    ) -> Result<Output, String> {
        let sources = fs::read_to_string(self.0.dir.join("sources.jsonl")).map_err(err)?;
        let (first, rest) = sources.split_once('\n').ok_or("no sources are listed")?;
        let mut manifest = SourceManifest::from_json_line(first).map_err(|e| e.detail)?;
        edit(&mut manifest);
        let path = self.0.dir.join(format!("{case}.jsonl"));
        let changed = format!("{}\n{rest}", manifest.to_canonical_json());
        fs::write(&path, changed).map_err(err)?;
        let mut command = self.0.command(args, OBSERVED)?;
        answer(command.env("FDCARE_ATLAS_SOURCES", path))
    }

    /// The seeded artifacts again, for `case` to change, without the folder `left_out`.
    fn copied(&self, case: &str, left_out: &str) -> Result<PathBuf, String> {
        let to = self.0.dir.join("access").join(case);
        copy(&self.artifacts(), &to, Path::new(left_out))?;
        Ok(to)
    }
}

fn copy(from: &Path, to: &Path, left_out: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(err)?;
    for entry in fs::read_dir(from).map_err(err)? {
        let path = entry.map_err(err)?.path();
        if path.ends_with(left_out) {
            continue;
        }
        let to = to.join(path.file_name().ok_or("an unnamed entry")?);
        if path.is_dir() {
            copy(&path, &to, left_out)?;
        } else {
            fs::copy(&path, &to).map_err(err)?;
        }
    }
    Ok(())
}

/// One line saying which of `facts` held, and whether all did.
pub(crate) fn report(facts: &[(&str, bool)]) -> (bool, String) {
    let ok = facts.iter().all(|(_, held)| *held);
    let each: String = facts
        .iter()
        .map(|(name, held)| format!(",\"{name}\":{held}"))
        .collect();
    (ok, format!("{{\"ok\":{ok}{each}}}\n"))
}

/// From a census to the rights of the core it counted, by the command the census prints.
fn core(asks: &Asks<'_>) -> Result<Output, String> {
    let census = answered(asks.0.read(&["atlas", "gaps"], OBSERVED)?)?;
    let shown = answered(asks.follow(&offered(&census, "data rights show")?)?)?;
    let rights = only(&shown, &RIGHTS)?;
    let field = |path: &[&str]| text(&shown, path);
    let as_of = ["anchor", "as_of"];
    let back = answered(asks.follow(&offered(&shown, "atlas gaps")?)?)?;
    Ok(verdict(report(&[
        (
            "the_core_that_was_counted",
            field(&["data", "sources", "artifact"])? == asks.artifact("manifest.txt")?,
        ),
        (
            "its_sources",
            shown_sources(&shown)? == listed(&asks.0.dir.join("sources.jsonl"))?,
        ),
        (
            "its_lineage_node",
            text(rights, &["lineage_node", "digest"])?
                == node_on_file(&asks.artifacts().join("core"))?,
        ),
        (
            "the_same_instant",
            field(&as_of)? == text(&census, &as_of)?
                && field(&["data", "sources", "observed_at"])? == field(&as_of)?,
        ),
        (
            "not_derived_from_share_alike",
            text(rights, &["odbl_class"])? == "NotDerived"
                && text(rights, &["public_use", "verdict"])? == "BundleNotRequired",
        ),
        (
            "and_back_to_the_same_census",
            at(&back, &["data", "atlas"]) == at(&census, &["data", "atlas"]),
        ),
    ])))
}

/// The layer beside that core: its own source, its class, and the core as nothing but keys.
fn layer(asks: &Asks<'_>) -> Result<Output, String> {
    let (id, core) = (
        asks.artifact("odbl-manifest.txt")?,
        asks.artifact("manifest.txt")?,
    );
    let raw = asks.rights(&id, &[])?;
    // The first row's identifier and coordinates: made up, and still nothing this read prints.
    let hidden = !["900000001", "300000000", "970000000"]
        .iter()
        .any(|digits| raw.1.contains(digits));
    let shown = answered(raw)?;
    let rights = only(&shown, &RIGHTS)?;
    let keys: Vec<String> = list(rights, &["lineage_node", "inputs"])?
        .iter()
        .filter(|input| text(input, &["role"]).is_ok_and(|role| role == "KeyOnlyJoin"))
        .map(|input| text(input, &["digest"]))
        .collect::<Result<_, _>>()?;
    let joined = answered(asks.follow(&offered(&shown, "data rights show")?)?)?;
    let why = asks.follow(&offered(&shown, "why")?)?;
    Ok(verdict(report(&[
        (
            "its_sources",
            shown_sources(&shown)? == listed(&asks.0.dir.join("odbl-sources.jsonl"))?,
        ),
        (
            "its_lineage_node",
            text(rights, &["lineage_node", "digest"])?
                == node_on_file(&asks.artifacts().join("odbl"))?,
        ),
        (
            "share_alike",
            text(rights, &["odbl_class"])? == "DerivativeDatabase"
                && text(rights, &["stored_lane"])? == "OdblT1Sa",
        ),
        (
            "the_core_gives_keys_only",
            keys.iter()
                .map(|key| format!("atlas:{key}"))
                .eq([core.clone()]),
        ),
        (
            "its_release_would_refuse",
            text(rights, &["public_use", "refusal_code"])? == "267" && why.0 == 0,
        ),
        (
            "leads_to_its_core",
            text(&joined, &["data", "sources", "artifact"])? == core,
        ),
        ("prints_no_geometry", hidden),
    ])))
}

/// `[sink, encoding, "Allow" or the refusal code]` of the read path, as the matrix labels `class`.
fn labelled(matrix: &TomlDocument, class: &str) -> BTreeSet<[String; 3]> {
    let cells = matrix.get("cell").and_then(TomlValue::as_array);
    cells
        .unwrap_or_default()
        .iter()
        .filter_map(|cell| {
            let field = |name: &str| cell.get(name)?.as_str();
            let refusal = cell.get("refusal").and_then(TomlValue::as_u16);
            (field("class")? == class && field("path")? == "read").then_some([
                field("sink")?.to_owned(),
                field("encoding")?.to_owned(),
                refusal.map_or_else(|| "Allow".to_owned(), |code| code.to_string()),
            ])
        })
        .collect()
}

/// What `data rights show` says of the core and of the layer, against the labels of the matrix.
fn matrix_cells(asks: &Asks<'_>, repo_root: &Path) -> Result<Output, String> {
    let raw = fs::read_to_string(repo_root.join("registries/lane_sink_matrix.toml"));
    let matrix = parse_toml(&raw.map_err(err)?).map_err(err)?;
    let (mut cells, mut allowed) = (0, 0);
    let mut differing = Vec::new();
    for (class, pin) in [("L-CORE", "manifest.txt"), ("L-ODBL", "odbl-manifest.txt")] {
        let shown = answered(asks.rights(&asks.artifact(pin)?, &[])?)?;
        let printed = list(only(&shown, &RIGHTS)?, &["flow_checks"])?
            .iter()
            .map(|check| {
                let field = |name: &str| text(check, &[name]);
                let said = match field("label_verdict")?.as_str() {
                    "Allow" => "Allow".to_owned(),
                    _ => field("refusal_code")?,
                };
                Ok([field("sink")?, field("encoding")?, said])
            })
            .collect::<Result<BTreeSet<_>, String>>()?;
        let expected = labelled(&matrix, class);
        cells += expected.len();
        allowed += expected.iter().filter(|cell| cell[2] == "Allow").count();
        differing.extend(
            expected
                .symmetric_difference(&printed)
                .map(|cell| format!("\"{class} {}\"", cell.join(" "))),
        );
    }
    let ok = differing.is_empty() && allowed > 0 && allowed < cells;
    Ok(verdict((
        ok,
        format!(
            "{{\"ok\":{ok},\"cells\":{cells},\"allowed\":{allowed},\"forbidden\":{},\"differing\":{},\"first\":[{}]}}\n",
            cells - allowed,
            differing.len(),
            differing[..differing.len().min(4)].join(",")
        ),
    )))
}

fn run(
    phase: &str,
    root: &Path,
    repo_root: &Path,
    binary: Option<&Path>,
) -> Result<Output, String> {
    let binary = binary.ok_or("the compiled fdcare binary is required (FDCARE_BIN)")?;
    let dir = root.join(atlas::DIR);
    let asks = Asks(Reader { root, dir, binary });
    match phase {
        "core" => core(&asks),
        "layer" => layer(&asks),
        "layer-to-an-agent" => asks.rights(
            &asks.artifact("odbl-manifest.txt")?,
            &["--sink", "agent_context"],
        ),
        "neg-release" => asks.rights(
            &asks.artifact("odbl-manifest.txt")?,
            &["--sink", "public_release"],
        ),
        "neg-node-gone" => asks.rights_in(&asks.copied(phase, "core/lineage")?),
        "neg-node-changed" => {
            let tree = asks.copied(phase, "core/lineage")?;
            let name = node_on_file(&asks.artifacts().join("core"))?;
            let folder = tree.join("core/lineage");
            fs::create_dir_all(&folder).map_err(err)?;
            let own = asks.artifacts().join(format!("core/lineage/{name}.bin"));
            let mut bytes = fs::read(own).map_err(err)?;
            *bytes.last_mut().ok_or("an empty node")? ^= 1;
            fs::write(folder.join(format!("{name}.bin")), bytes).map_err(err)?;
            asks.rights_in(&tree)
        }
        // A sound node under its own digest, but the layer's and not the core's.
        "neg-node-of-another" => {
            let tree = asks.copied(phase, "core/lineage")?;
            let other = asks.artifacts().join("odbl/lineage");
            copy(&other, &tree.join("core/lineage"), Path::new("-"))?;
            asks.rights_in(&tree)
        }
        // The core's manifest says it is the share-alike layer, under a pin that fits what it says.
        "neg-relabelled" => {
            let tree = asks.copied(phase, "core/manifests")?;
            let own = asks.artifact("manifest.txt")?.replace("atlas:", "");
            let own = asks.artifacts().join(format!("core/manifests/{own}.json"));
            let sound = fs::read_to_string(own).map_err(err)?;
            let changed = sound.replacen("\"lane\":\"CoreT0T1\"", "\"lane\":\"OdblT1Sa\"", 1);
            if changed == sound {
                return Err("the manifest names no lane to change".into());
            }
            let pin = Digest32::blake3(changed.as_bytes()).to_hex();
            let folder = tree.join("core/manifests");
            fs::create_dir_all(&folder).map_err(err)?;
            fs::write(folder.join(format!("{pin}.json")), changed).map_err(err)?;
            let artifact = format!("atlas:{pin}");
            let args = ["data", "rights", "show", "--artifact", &artifact];
            asks.0.call(&args, OBSERVED, &tree, &pin)
        }
        // A source nobody may acquire is no gap to fill: the census that lists it is not made.
        "neg-forbidden-source" => {
            let policy = PolicyRef::mint("synthetic-policy").map_err(err)?;
            asks.relisted(phase, &["atlas", "gaps"], |first| {
                first.access = AccessState::Forbidden { policy };
            })
        }
        "neg-unconfirmed-terms" => {
            let artifact = asks.artifact("manifest.txt")?;
            let args = ["data", "rights", "show", "--artifact", &artifact];
            asks.relisted(phase, &args, |first| {
                first.rights.terms = TermsStatus::Unconfirmed;
            })
        }
        "matrix-cells" => matrix_cells(&asks, repo_root),
        "core-to-an-agent" => asks.rights(
            &asks.artifact("manifest.txt")?,
            &["--sink", "agent_context"],
        ),
        "neg-early" => {
            let artifact = asks.artifact("manifest.txt")?;
            asks.0.read(
                &["data", "rights", "show", "--artifact", &artifact],
                TOO_EARLY,
            )
        }
        // Nothing is said of this site's acreage, and no number stands in for it.
        "neg-undeclared" => asks.0.read(
            &["atlas", "node", "show", "S-1", "--attr", "acreage"],
            OBSERVED,
        ),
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
                format!("reads-access {phase} failed: {e}\n"),
            )
        })
}

/// CLI entry point for `xtask reads-access-fixture <phase>`, over a sandbox the atlas fixture seeded.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> Output {
    let path = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let world_dir = path("FDCARE_WORLD_DIR")
        .unwrap_or_else(|| repo_root.join("target/test-logs/atlas-standalone"));
    execute_in_sandbox(args, &world_dir, repo_root, path("FDCARE_BIN").as_deref())
}

fn yes() -> JsonValue {
    JsonValue::Bool(true)
}

fn int(value: i128) -> JsonValue {
    JsonValue::Int(value)
}

fn s(value: &str) -> JsonValue {
    JsonValue::str(value)
}

fn step(
    name: &str,
    expect: Expect,
    [fixture, phase]: [&str; 2],
    facts: &[(&str, JsonValue)],
) -> Step {
    let expect = facts
        .iter()
        .try_fold(expect, |expect, (path, value)| {
            expect.with_json_path(path, value.clone())
        })
        .expect("reads-access expectation");
    let argv = ["xtask", fixture, phase].map(str::to_owned);
    Step::new(name, argv.to_vec(), expect)
}

fn passes(name: &str, from: [&str; 2], facts: &[(&str, JsonValue)]) -> Step {
    step(name, Expect::ok(), from, facts)
}

fn refuses(name: &str, from: [&str; 2], code: u16) -> Step {
    let exit = RefusalCatalog::embedded_m0()
        .exit_for_code(code)
        .expect("a registered refusal")
        .as_i32();
    let expect = Expect::ok()
        .with_exit(exit)
        .with_refusal(RefusalCode::from_u16(code));
    let named = s(&format!("FDCARE-REF-{code:03}"));
    let facts = [("/status", s("refused")), ("/refusal/code", named)];
    step(name, expect, from, &facts)
}

fn here(phase: &str) -> [&str; 2] {
    ["reads-access-fixture", phase]
}

fn holds(phase: &str) -> Step {
    passes(phase, here(phase), &[("/ok", yes())])
}

/// `e2e:m0-reads-access`: each refusal beside a read of the same source that succeeds.
#[must_use]
pub fn e2e_script() -> Script {
    Script {
        name: "m0-reads-access".to_owned(),
        description: "The access and rights reads of M0 through the compiled binary: every access state of the census against the generating rule; the census's own command to the rights, sources and recorded lineage node of the core it counted; the share-alike layer beside it, which may not be released without its bundle; an artifact whose node is missing, changed or another's is refused; signed demand revisions and a protected count that stays withheld; law topics by their plan names, a misspelt one corrected and a later milestone's refused".to_owned(),
        world_id: "sim-m0-reads-access-001".to_owned(),
        seed: 77,
        steps: vec![
            passes("seed-atlas", ["atlas-fixture", "seed"], &[("/provenance", s("Sim")), ("/sources", int(3))]),
            passes("census", ["atlas-fixture", "gaps"], &[("/ok", yes()), ("/differing_cells", int(0))]),
            passes(
                "every-access-state",
                ["atlas-fixture", "gaps-every-access"],
                &[
                    ("/ok", yes()),
                    ("/states", int(9)),
                    ("/differing_cells", int(0)),
                    ("/without_rows/5", s("Forbidden:synthetic-policy")),
                ],
            ),
            refuses("neg-forbidden-source", here("neg-forbidden-source"), 257),
            refuses("neg-undeclared", here("neg-undeclared"), 700),
            passes("atlas-rules", ["atlas-fixture", "rules"], &[("/verb", s("atlas rules list")), ("/data/atlas_rules/rules/1/id", s("jurisdiction"))]),
            holds("core"),
            holds("layer"),
            passes(
                "layer-to-an-agent",
                here("layer-to-an-agent"),
                &[("/verb", s("data rights show")), ("/data/sources/layer", s("Odbl")), ("/data/sources/rights/0/public_use/refusal_code", s("267"))],
            ),
            refuses("neg-release", here("neg-release"), 267),
            refuses("neg-node-gone", here("neg-node-gone"), 266),
            refuses("neg-node-of-another", here("neg-node-of-another"), 266),
            refuses("neg-node-changed", here("neg-node-changed"), 235),
            refuses("neg-relabelled", here("neg-relabelled"), 265),
            refuses("neg-early", here("neg-early"), 108),
            passes(
                "atlas-unchanged",
                ["atlas-fixture", "unchanged"],
                &[("/ledger_unchanged", yes()), ("/artifacts_unchanged", yes())],
            ),
            passes("seed-demand", ["demand-fixture", "seed"], &[("/provenance", s("Sim")), ("/wonder_vintages", int(5))]),
            passes(
                "revisions",
                ["demand-fixture", "cli-revisions"],
                &[("/steps/0", s("DerivedNet:+0-1")), ("/steps/1", s("DerivedNet:+3-0")), ("/byte_identical", yes())],
            ),
            passes(
                "protected",
                ["demand-fixture", "cli-protected"],
                &[("/states/US-NV/0", s("Protected")), ("/counts_shown", int(0))],
            ),
            refuses("neg-small-count", ["demand-fixture", "neg-small-count"], 255),
            passes("seed-law", ["m0-reads-law-fixture", "seed"], &[("/provenance", s("Sim"))]),
            passes(
                "topic",
                ["m0-reads-law-fixture", "rules-show"],
                &[("/verb", s("rules show")), ("/data/rules/edition", s("US-TX-PRENEED-2026-SYNTH"))],
            ),
            passes(
                "topic-corrected",
                ["m0-reads-law-fixture", "unknown-topic-and-fix"],
                &[("/refused_with", int(346)), ("/followed", s("rules show --jur US-TX --topic preneed --date 2026-12-01")), ("/edition", s("US-TX-PRENEED-2026-SYNTH"))],
            ),
            refuses("neg-later-topic", ["m0-reads-law-fixture", "later-topic-524"], 524),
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

/// `e2e:data-verbs` (BD-059): GATE-DATA-01's arms, one release refused and one flow allowed, a source
/// with unconfirmed terms and a protected count, all through the data commands of `fdcare`.
#[must_use]
pub fn data_verbs_script() -> Script {
    let firewall = |phase| ["cli-reads-fixture", phase];
    Script {
        name: "data-verbs".to_owned(),
        description: "The data verbs of M0 through the compiled binary: `data verify-firewall` runs all 664 checks of GATE-DATA-01 and fails on one planted false allow and one false denial; `data rights show` gives the verdict the lane and sink matrix has for each of the 32 cells of a core and of the share-alike layer beside it; a share-alike release refuses 267 and a source with unconfirmed terms 260; a count from 1 to 9 refuses 255".to_owned(),
        world_id: "sim-data-verbs-001".to_owned(),
        seed: 59,
        steps: vec![
            passes("seed-firewall", firewall("seed"), &[("/ok", yes()), ("/provenance", s("Sim"))]),
            passes(
                "firewall",
                firewall("firewall-full"),
                &[("/same_as_builder", yes()), ("/arm-a", s("224")), ("/arm-b", s("384")), ("/arm-c", s("47")), ("/arm-d", s("9"))],
            ),
            refuses("neg-false-allow", firewall("neg-false-allow"), 259),
            refuses("neg-false-denial", firewall("neg-false-denial"), 236),
            passes("seed-atlas", ["atlas-fixture", "seed"], &[("/provenance", s("Sim")), ("/sources", int(3))]),
            passes(
                "matrix-cells",
                here("matrix-cells"),
                &[("/ok", yes()), ("/cells", int(32)), ("/allowed", int(11)), ("/forbidden", int(21)), ("/differing", int(0))],
            ),
            passes(
                "core-to-an-agent",
                here("core-to-an-agent"),
                &[
                    ("/verb", s("data rights show")),
                    ("/data/sources/rights/0/stored_lane", s("CoreT0T1")),
                    ("/data/sources/rights/0/flow_checks/0/label_verdict", s("Allow")),
                    ("/data/sources/rights/0/flow_checks/1/label_verdict", s("Allow")),
                ],
            ),
            refuses("neg-release", here("neg-release"), 267),
            refuses("neg-unconfirmed-terms", here("neg-unconfirmed-terms"), 260),
            passes(
                "atlas-unchanged",
                ["atlas-fixture", "unchanged"],
                &[("/ledger_unchanged", yes()), ("/artifacts_unchanged", yes())],
            ),
            passes("seed-demand", ["demand-fixture", "seed"], &[("/provenance", s("Sim")), ("/wonder_vintages", int(5))]),
            passes(
                "protected",
                ["demand-fixture", "cli-protected"],
                &[("/states/US-NV/0", s("Protected")), ("/counts_shown", int(0))],
            ),
            refuses("neg-small-count", ["demand-fixture", "neg-small-count"], 255),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::e2e::parse_json;

    #[test]
    fn a_fact_that_does_not_hold_fails_the_phase_and_is_named() {
        let (ok, line) = report(&[("one", true), ("two", false)]);
        assert_eq!(
            (ok, line.as_str()),
            (false, "{\"ok\":false,\"one\":true,\"two\":false}\n")
        );
        assert!(report(&[("one", true)]).0);
    }

    #[test]
    fn an_offered_command_is_taken_word_for_word_and_only_if_it_is_there() {
        let answer = parse_json(
            r#"{"next_actions":[{"command":{"verb":"why","argv":["267"]}},{"command":{"verb":"data rights show","argv":["--artifact","atlas:0a"]}}]}"#,
        )
        .unwrap();
        assert_eq!(
            offered(&answer, "data rights show").unwrap().join(" "),
            "data rights show --artifact atlas:0a"
        );
        assert!(offered(&answer, "atlas gaps").is_err());
    }

    #[test]
    fn every_refusal_step_names_its_code_and_an_unknown_phase_is_a_usage_error() {
        let steps = [e2e_script(), data_verbs_script()].map(|script| script.steps);
        for step in steps
            .iter()
            .flatten()
            .filter(|step| step.name.starts_with("neg-"))
        {
            assert!(step.expect.refusal.is_some(), "{}", step.name);
        }
        let root = std::env::temp_dir();
        let args = ["no-such-phase".to_owned()];
        assert_eq!(execute_in_sandbox(&args, &root, &root, Some(&root)).0, 2);
        assert_eq!(execute_in_sandbox(&args, &root, &root, None).0, 5);
    }
}
