//! `e2e:wp-09-m0` (bead 1.87): the atlas skeleton, its gaps census and the demand importer as one.
//!
//! Each of the three has a scenario of its own (`atlas-skeleton`, `atlas-gaps`, `demand-importer`).
//! Here they share one sandbox, and each works on what the one before it filed: the census is read
//! from the crossing the skeleton published, and the places in the filed census are the ones the
//! demand archives are asked about. Seven sites are enough for that, because their places are chosen
//! to meet the synthetic releases in every way they can: counted, withheld, without a release, and
//! with deaths but no site. The phases below read the compiled `fdcare` only. What they should find
//! stands in the script, taken from the fixture's tables and not from another read.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::ids::Digest32;

use crate::atlas::{self, OBSERVED, Reader, at, number, text};
use crate::demand;
use crate::e2e::{Expect, JsonValue, PathPat, RefusalCode, Script, Step, parse_json};

const CENSUS: [&str; 3] = ["data", "atlas", "rows"];
const REVISIONS: [&str; 3] = ["data", "demand", "steps"];
/// The filed releases without a withheld cell, and those with one.
const ARCHIVES: [&str; 2] = ["exact", "protected"];
const ATTRIBUTES: [&str; 7] = [
    "archetype",
    "capacity",
    "columbarium-capacity",
    "inventory",
    "jurisdiction",
    "mausoleum-capacity",
    "operating-status",
];
const USAGE: &str = "Usage: xtask wp09-fixture <nodes|places|pair|rows|neg-no-lane|neg-no-evidence|neg-status-probability|neg-unclassed-inventory|neg-known-inventory|neg-mausoleum-number>\n";

type Output = (i32, String, String);

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub(crate) fn list<'a>(value: &'a JsonValue, path: &[&str]) -> Result<&'a [JsonValue], String> {
    at(value, path)
        .and_then(JsonValue::as_array)
        .ok_or_else(|| format!("missing {}", path.join(".")))
}

pub(crate) fn only<'a>(value: &'a JsonValue, path: &[&str]) -> Result<&'a JsonValue, String> {
    match list(value, path)? {
        [row] => Ok(row),
        rows => Err(format!("{} rows at {}, not 1", rows.len(), path.join("."))),
    }
}

/// The one number that the claim `id` of `answer` states.
pub(crate) fn stated(answer: &JsonValue, id: &str) -> Result<String, String> {
    let claim = list(answer, &["data", "claims"])?
        .iter()
        .find(|claim| text(claim, &["id"]).is_ok_and(|held| held == id))
        .ok_or("a row names a claim that is not in its answer")?;
    match (at(claim, &["repr", "lo"]), at(claim, &["repr", "hi"])) {
        (Some(JsonValue::Float(lo)), Some(JsonValue::Float(hi))) if lo == hi => Ok(lo.clone()),
        _ => Err(format!("{id} is not one number")),
    }
}

/// The answer of a read that gave one, whether or not something in it is stale or missing.
pub(crate) fn answered((exit, stdout, stderr): Output) -> Result<JsonValue, String> {
    if !matches!(exit, 0 | 4) {
        return Err(format!("exit {exit}: {stdout}{stderr}"));
    }
    parse_json(stdout.trim()).map_err(err)
}

struct Asks<'a> {
    root: &'a Path,
    atlas: Reader<'a>,
}

impl Asks<'_> {
    fn atlas(&self, args: &[&str]) -> Result<JsonValue, String> {
        answered(self.atlas.read(args, OBSERVED)?)
    }

    fn demand(&self, archive: &str, args: &[&str]) -> Result<JsonValue, String> {
        answered(demand::read(
            self.root,
            Some(self.atlas.binary),
            archive,
            args,
        )?)
    }
}

/// Every row that `args` lists, `limit` to a page, each as `typed` spells it with its own page at
/// hand, and the number of pages.
fn paged(
    ask: impl Fn(&[&str]) -> Result<JsonValue, String>,
    args: &[&str],
    limit: &str,
    rows: &[&str],
    typed: impl Fn(&JsonValue, &JsonValue) -> Result<String, String>,
) -> Result<(Vec<String>, usize), String> {
    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    for pages in 1..=100 {
        let mut argv = args.to_vec();
        argv.extend(["--limit", limit]);
        if let Some(cursor) = &cursor {
            argv.extend(["--cursor", cursor]);
        }
        let answer = ask(&argv)?;
        for row in list(&answer, rows)? {
            seen.push(typed(&answer, row)?);
        }
        cursor = text(&answer, &["page", "next_cursor"]).ok();
        if cursor.is_none() {
            return Ok((seen, pages));
        }
    }
    Err(format!("{args:?} never ends"))
}

/// INV-ATLAS-2: every site of the rule is listed, each with its identity, source, vintage and lane.
fn nodes(asks: &Asks) -> Result<Output, String> {
    let (mut listed, pages) = paged(
        |args| asks.atlas(args),
        &["atlas", "search"],
        "2",
        &CENSUS,
        |_, row| {
            for field in ["source_id", "source_vintage", "location_claim_id"] {
                if text(row, &["node", field])?.is_empty() {
                    return Err(format!("a node has an empty {field}"));
                }
            }
            let (site, lane) = (
                text(row, &["node", "site_id"])?,
                text(row, &["node", "lane"])?,
            );
            Ok(format!("{site} {lane}"))
        },
    )?;
    listed.sort();
    let expected: Vec<String> = atlas::read_sites(&asks.atlas.dir)?
        .into_keys()
        .map(|site| format!("{site} CoreT0T1"))
        .collect();
    let ok = listed == expected;
    Ok(atlas::verdict((
        ok,
        format!(
            "{{\"ok\":{ok},\"nodes\":{},\"pages\":{pages}}}\n",
            listed.len()
        ),
    )))
}

/// How the places of the filed census meet the places of the filed deaths. A place that only one of
/// them knows is named, and neither side fills in for the other.
fn places(asks: &Asks) -> Result<Output, String> {
    let census = fs::read_to_string(asks.atlas.dir.join("census.jsonl"))
        .map_err(|e| format!("BD-044 filed no census: {e}"))?;
    let (mut sites, mut unplaced) = (BTreeSet::new(), 0);
    for page in census.lines() {
        for row in list(&parse_json(page).map_err(err)?, &CENSUS)? {
            match text(row, &["jurisdiction"]) {
                Ok(place) => {
                    sites.insert(place);
                }
                Err(_) => unplaced += number(row, &["total"])?,
            }
        }
    }
    let mut deaths = BTreeSet::new();
    for archive in ARCHIVES {
        let ask = |args: &[&str]| asks.demand(archive, args);
        let region = |_: &JsonValue, row: &JsonValue| text(row, &["region"]);
        deaths.extend(paged(ask, &["revisions"], "1000", &REVISIONS, region)?.0);
    }

    let mut met = Vec::new();
    for place in sites.union(&deaths) {
        let mut states = Vec::new();
        for archive in ARCHIVES {
            let answer = asks.demand(archive, &["show", "--geo", place, "--basis", "Residence"])?;
            if !text(&answer, &["data", "demand", "use"])?.contains("no publication authority") {
                return Err(
                    "an answer about deaths does not say that nobody may publish it".into(),
                );
            }
            let rows = list(&answer, &["data", "demand", "rows"])?;
            states.push(match rows {
                [] => text(&answer, &["data", "demand", "selection_state"])?,
                [row] => text(row, &["state"])?,
                _ => return Err(format!("{place} has {} rows", rows.len())),
            });
        }
        met.push(format!("\"{place}\":\"{}\"", states.join("/")));
    }
    for place in deaths.difference(&sites) {
        let census = asks.atlas(&["atlas", "gaps", "--state", place])?;
        if !list(&census, &CENSUS)?.is_empty() {
            return Err(format!(
                "the census has rows for {place}, where there is no site"
            ));
        }
    }
    let named = |a: &BTreeSet<String>, b: &BTreeSet<String>| {
        let names: Vec<&str> = a.difference(b).map(String::as_str).collect();
        names.join(" ")
    };
    Ok((
        0,
        format!(
            "{{\"ok\":true,\"exact_and_protected\":{{{}}},\"sites_only\":\"{}\",\"deaths_only\":\"{}\",\"unplaced_attributes\":{unplaced}}}\n",
            met.join(","),
            named(&sites, &deaths),
            named(&deaths, &sites),
        ),
        String::new(),
    ))
}

/// New Mexico has a cemetery whose remaining space nobody has measured, and a month in which the
/// source counted no deaths. The first must not read as zero, nor the second as unknown.
fn pair(asks: &Asks) -> Result<Output, String> {
    let census = asks.atlas(&["atlas", "gaps", "--state", "US-NM", "--attr", "inventory"])?;
    let cell = only(&census, &CENSUS)?;
    let node = asks.atlas(&["atlas", "node", "show", "S-3", "--attr", "inventory"])?;
    let inventory = only(&node, &CENSUS)?;
    let printed = node.to_canonical_json();
    let numbered = stated(&node, &text(inventory, &["claim_ref"])?).is_ok()
        || ["3000033", "9000033"].iter().any(|n| printed.contains(n));
    let show = ["show", "--geo", "US-NM", "--basis", "Residence"];
    let show = asks.demand("exact", &show)?;
    let deaths = only(&show, &["data", "demand", "rows"])?;
    Ok((
        0,
        format!(
            "{{\"ok\":true,\"inventory\":\"{}\",\"inventory_unknown\":{},\"inventory_total\":{},\"inventory_number\":{numbered},\"deaths\":\"{}\",\"deaths_recorded\":{}}}\n",
            text(inventory, &["state"])?,
            number(cell, &["counts", "unknown"])?,
            number(cell, &["total"])?,
            text(deaths, &["state"])?,
            stated(&show, &text(deaths, &["claim_ref"])?)?,
        ),
        String::new(),
    ))
}

/// The rows of a listing read whole are the rows of its filtered parts read one to a page.
fn rows(asks: &Asks) -> Result<Output, String> {
    let cell = |_: &JsonValue, row: &JsonValue| Ok(row.to_canonical_json());
    let gaps = |filter: &[&str], limit: &str| {
        let args = [&["atlas", "gaps"][..], filter].concat();
        paged(|args| asks.atlas(args), &args, limit, &CENSUS, cell)
    };
    let step = |page: &JsonValue, row: &JsonValue| {
        let mut out = Vec::new();
        for path in [
            &["region"][..],
            &["slot"],
            &["from", "vintage"],
            &["to", "vintage"],
            &["change", "state"],
        ] {
            out.push(text(row, path)?);
        }
        if let Some(JsonValue::Object(counts)) = at(row, &["change", "claim_refs"]) {
            for (name, id) in counts {
                let id = id.as_str().ok_or("a count has no claim")?;
                out.push(format!("{name}={}", stated(page, id)?));
            }
        }
        Ok(out.join(" "))
    };
    let revisions = |filter: &[&str], limit: &str| {
        let args = [&["revisions"][..], filter].concat();
        let ask = |args: &[&str]| asks.demand("exact", args);
        paged(ask, &args, limit, &REVISIONS, step)
    };
    // The rows of every part, in the order in which the whole would sort them.
    let parts = |parts: Vec<(Vec<String>, usize)>| {
        let pages: usize = parts.iter().map(|(_, pages)| pages).sum();
        let mut rows: Vec<String> = parts.into_iter().flat_map(|(rows, _)| rows).collect();
        rows.sort();
        (rows, pages)
    };
    let whole = |(mut rows, _): (Vec<String>, usize)| {
        rows.sort();
        rows
    };

    let census = whole(gaps(&[], "1000")?);
    let (by_attribute, attribute_pages) = parts(
        ATTRIBUTES
            .iter()
            .map(|name| gaps(&["--attr", name], "1"))
            .collect::<Result<_, _>>()?,
    );
    let (by_place, place_pages) = parts(
        ["US-NM", "US-NV", "US-NY", "US-TX", "Unknown"]
            .iter()
            .map(|place| gaps(&["--state", place], "1"))
            .collect::<Result<_, _>>()?,
    );
    let steps = whole(revisions(&[], "1000")?);
    let (by_region, region_pages) = parts(
        ["US-NM", "US-OK", "US-TX"]
            .iter()
            .map(|place| revisions(&["--geo", place], "1"))
            .collect::<Result<_, _>>()?,
    );
    let ok = census == by_attribute && census == by_place && steps == by_region;
    Ok(atlas::verdict((
        ok,
        format!(
            "{{\"ok\":{ok},\"census_rows\":{},\"attribute_pages\":{attribute_pages},\"place_pages\":{place_pages},\"revisions\":{},\"region_pages\":{region_pages}}}\n",
            census.len(),
            steps.len(),
        ),
    )))
}

/// The published crossing under a manifest that names no lane, with its digest made right again.
fn no_lane(asks: &Asks) -> Result<Output, String> {
    let published = asks.atlas.dir.join("artifacts/core");
    let pin = fs::read_to_string(asks.atlas.dir.join("manifest.txt")).map_err(err)?;
    let manifest = published
        .join("manifests")
        .join(format!("{}.json", pin.trim()));
    let manifest = fs::read_to_string(manifest).map_err(err)?;
    let altered = manifest.replacen("\"lane\":\"CoreT0T1\"", "\"lane\":\"\"", 1);
    if altered == manifest {
        return Err("the manifest names no lane to take away".into());
    }
    let root = asks.atlas.dir.join("no-lane");
    let pin = Digest32::blake3(altered.as_bytes()).to_hex();
    let path = root.join("core/manifests").join(format!("{pin}.json"));
    demand::write(&path, altered.as_bytes())?;
    for entry in fs::read_dir(published.join("csv")).map_err(err)? {
        let entry = entry.map_err(err)?;
        let content = fs::read(entry.path()).map_err(err)?;
        demand::write(&root.join("core/csv").join(entry.file_name()), &content)?;
    }
    asks.atlas.call(&["atlas", "gaps"], OBSERVED, &root, &pin)
}

fn run(phase: &str, root: &Path, binary: Option<&Path>) -> Result<Output, String> {
    let binary = binary.ok_or("the compiled fdcare binary is required (FDCARE_BIN)")?;
    let dir = root.join(atlas::DIR);
    let asks = Asks {
        root,
        atlas: Reader { root, dir, binary },
    };
    match phase {
        "nodes" => nodes(&asks),
        "places" => places(&asks),
        "pair" => pair(&asks),
        "rows" => rows(&asks),
        "neg-no-lane" => no_lane(&asks),
        // No site of the table says anything about its acreage.
        "neg-no-evidence" => {
            let args = ["atlas", "node", "show", "S-1", "--attr", "acreage"];
            asks.atlas.read(&args, OBSERVED)
        }
        "neg-status-probability"
        | "neg-unclassed-inventory"
        | "neg-known-inventory"
        | "neg-mausoleum-number" => {
            let case = phase.trim_start_matches("neg-");
            let root = asks.atlas.dir.join("refused").join(case);
            let pin = fs::read_to_string(root.join("manifest.txt")).map_err(err)?;
            asks.atlas
                .call(&["atlas", "gaps"], OBSERVED, &root, pin.trim())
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
    _repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> Output {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    world_dir
        .canonicalize()
        .map_err(err)
        .and_then(|root| run(phase, &root, fdcare_bin))
        .unwrap_or_else(|e| (5, String::new(), format!("wp-09 {phase} failed: {e}\n")))
}

/// CLI entry point for `xtask wp09-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> Output {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let world_dir = var("FDCARE_WORLD_DIR")
        .unwrap_or_else(|| repo_root.join("target/test-logs/wp09-standalone"));
    execute_in_sandbox(args, &world_dir, repo_root, var("FDCARE_BIN").as_deref())
}

/// `e2e:wp-09-m0`.
#[must_use]
pub fn e2e_script() -> Script {
    let int = JsonValue::Int;
    let s = |value: &str| JsonValue::str(value);
    let (yes, no) = (JsonValue::Bool(true), JsonValue::Bool(false));
    let expect = |expect: Expect, facts: &[(&str, JsonValue)]| {
        facts
            .iter()
            .try_fold(expect, |expect, (path, value)| {
                expect.with_json_path(path, value.clone())
            })
            .expect("wp-09 expectation")
    };
    let step = |name: &str, [fixture, phase]: [&str; 2], facts: &[(&str, JsonValue)]| {
        let argv = ["xtask", fixture, phase].map(str::to_owned);
        Step::new(name, argv.to_vec(), expect(Expect::ok(), facts))
    };
    // A step that files what a gate record cites, or what a later step reads.
    let filing = |file: &str, mut step: Step| {
        step.expect.evidence.push(PathPat::Exact(file.to_owned()));
        step
    };
    // A refusal says what it is and which command explains it.
    let refused = |name: &str, argv: &[&str], exit: i32, code: u16| {
        let refusal = Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code));
        let facts = [
            ("/status", s("refused")),
            ("/refusal/code", s(&format!("FDCARE-REF-{code}"))),
            ("/refusal/fix_cmd/verb", s("why")),
            ("/refusal/fix_cmd/argv/0", s(&code.to_string())),
        ];
        let argv = argv.iter().map(|arg| (*arg).to_owned()).collect();
        Step::new(name, argv, expect(refusal, &facts))
    };
    let atlas = |phase: &str, exit: i32, code: u16| {
        refused(phase, &["xtask", "atlas-fixture", phase], exit, code)
    };
    let demand = |phase: &str, exit: i32, code: u16| {
        refused(phase, &["xtask", "demand-fixture", phase], exit, code)
    };
    let here = |phase: &str, exit: i32, code: u16| {
        refused(phase, &["xtask", "wp09-fixture", phase], exit, code)
    };
    let mut steps = vec![
        step(
            "seed-places",
            ["atlas-fixture", "seed-places"],
            &[
                ("/provenance", s("Sim")),
                ("/sites", int(7)),
                ("/lane", s("CoreT0T1")),
            ],
        ),
        filing(
            "atlas/renders.tsv",
            step(
                "bd-043-skeleton",
                ["atlas-fixture", "renders"],
                &[
                    ("/ok", yes.clone()),
                    ("/renders", int(10_000)),
                    ("/states_seen", int(5)),
                    ("/naked_numbers", int(0)),
                    ("/wrong_scalars", int(0)),
                    ("/scenarios", int(2)),
                    ("/scenario_leaks", int(0)),
                ],
            ),
        ),
        step(
            "nodes",
            ["wp09-fixture", "nodes"],
            &[("/ok", yes.clone()), ("/nodes", int(7)), ("/pages", int(4))],
        ),
        filing(
            "atlas/census.jsonl",
            step(
                "bd-044-census",
                ["atlas-fixture", "gaps"],
                &[
                    ("/ok", yes.clone()),
                    ("/differing_cells", int(0)),
                    ("/cells", int(16)),
                    ("/attributes_counted", int(19)),
                ],
            ),
        ),
        step(
            "seed-demand",
            ["demand-fixture", "seed"],
            &[("/provenance", s("Sim")), ("/wonder_vintages", int(5))],
        ),
        filing(
            "demand/export.tsv",
            step(
                "bd-045-release",
                ["demand-fixture", "export"],
                &[
                    ("/ok", yes.clone()),
                    ("/enough_renders", yes.clone()),
                    ("/published_1_to_9", int(0)),
                    ("/narrowed", int(0)),
                    ("/rates_beside_withheld", int(0)),
                ],
            ),
        ),
        step(
            "places",
            ["wp09-fixture", "places"],
            &[
                ("/exact_and_protected/US-NM", s("Observed/Absent")),
                ("/exact_and_protected/US-NV", s("Absent/Protected")),
                ("/exact_and_protected/US-NY", s("Absent/Absent")),
                ("/exact_and_protected/US-OK", s("Observed/Protected")),
                ("/exact_and_protected/US-TX", s("Observed/Absent")),
                ("/sites_only", s("US-NY")),
                ("/deaths_only", s("US-OK")),
                ("/unplaced_attributes", int(3)),
            ],
        ),
        step(
            "pair",
            ["wp09-fixture", "pair"],
            &[
                ("/inventory", s("unknown")),
                ("/inventory_unknown", int(1)),
                ("/inventory_total", int(1)),
                ("/inventory_number", no),
                ("/deaths", s("Observed")),
                ("/deaths_recorded", JsonValue::Float("0.0".into())),
            ],
        ),
        step(
            "rows",
            ["wp09-fixture", "rows"],
            &[
                ("/ok", yes.clone()),
                ("/census_rows", int(16)),
                ("/attribute_pages", int(16)),
                ("/place_pages", int(16)),
                // Five cells between the first two releases, and the four of them left after that.
                ("/revisions", int(9)),
                ("/region_pages", int(9)),
            ],
        ),
        // Both floors: a cell below 10 deaths, and a rate its own edition calls unreliable.
        step(
            "floors",
            ["demand-fixture", "reliability"],
            &[
                ("/before_edition", s("Unreliable")),
                ("/after_edition", s("Reliable")),
                ("/later_rule_on_earlier_cell", int(271)),
            ],
        ),
        step(
            "no-backfill",
            ["demand-fixture", "coarse"],
            &[
                ("/only_the_total_is_shown", yes.clone()),
                ("/missing_total_from_members", int(255)),
            ],
        ),
        step(
            "seed-releases",
            ["linked-reads-fixture", "seed"],
            &[("/ok", yes.clone())],
        ),
        step(
            "boundary",
            ["linked-reads-fixture", "boundary"],
            &[("/ok", yes.clone()), ("/removed", int(24))],
        ),
    ];
    steps.extend([
        here("neg-no-lane", 7, 265),
        here("neg-no-evidence", 3, 700),
        here("neg-status-probability", 3, 262),
        here("neg-known-inventory", 3, 262),
        here("neg-mausoleum-number", 3, 262),
        here("neg-unclassed-inventory", 3, 706),
        atlas("neg-osm-id", 7, 254),
        atlas("neg-odbl-value", 7, 253),
        atlas("neg-manifest-byte", 8, 235),
        demand("neg-small-count", 7, 255),
        demand("neg-tampered", 8, 251),
        Step::new(
            "no-agent-publishes",
            ["fdcare", "act", "attest", "PublishConsumerDoc", "--json"]
                .map(str::to_owned)
                .to_vec(),
            expect(
                Expect::ok()
                    .with_exit(8)
                    .with_refusal(RefusalCode::from_u16(524)),
                &[("/refusal/code", s("FDCARE-REF-524"))],
            ),
        ),
        Step::new(
            "real-is-closed",
            [
                "fdcare",
                "--world",
                "real-prod-001",
                "scope",
                "status",
                "--json",
            ]
            .map(str::to_owned)
            .to_vec(),
            expect(
                Expect::ok()
                    .with_exit(7)
                    .with_refusal(RefusalCode::from_u16(325)),
                &[
                    ("/refusal/code", s("FDCARE-REF-325")),
                    ("/refusal/fix_cmd/verb", s("world list")),
                ],
            ),
        ),
        step(
            "atlas-unchanged",
            ["atlas-fixture", "unchanged"],
            &[("/ok", yes.clone())],
        ),
        step(
            "demand-unchanged",
            ["demand-fixture", "unchanged"],
            &[("/ok", yes.clone())],
        ),
        step(
            "releases-unchanged",
            ["linked-reads-fixture", "unchanged"],
            &[("/ok", yes)],
        ),
    ]);
    Script {
        name: "wp-09-m0".to_owned(),
        description: "WP-09 at M0 as one run: 10,000 renders of a published atlas show no unsupported number, its gaps census equals the generating table, and the places of the filed census are asked for deaths from the importer, whose 10,000-cell export shows no count from 1 to 9. Places known to one side only, withheld counts, an unmeasured inventory beside a measured zero and a downward revision on both sides of its freshness limit stay what they are; every refusal names itself and the command that explains it".to_owned(),
        world_id: "sim-wp09-m0-001".to_owned(),
        seed: 87,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listing_is_followed_to_its_end_and_a_claim_has_to_state_one_number() {
        let answer = |rows: &str, next: &str| {
            parse_json(&format!(
                r#"{{"data":{{"rows":[{rows}],"claims":[{{"id":"a","repr":{{"lo":0.0,"hi":0.0}}}},{{"id":"b","repr":{{"lo":1.0,"hi":2.0}}}},{{"id":"c","repr":{{"state":"unknown"}}}}]}},"page":{{"next_cursor":{next}}}}}"#
            ))
            .unwrap()
        };
        let ask = |args: &[&str]| {
            assert_eq!(args[..3], ["list", "--limit", "2"]);
            Ok(match args[3..] {
                [] => answer(r#""a","b""#, r#""next""#),
                ["--cursor", "next"] => answer(r#""c""#, "null"),
                _ => panic!("{args:?}"),
            })
        };
        let word =
            |_: &JsonValue, row: &JsonValue| row.as_str().map(str::to_owned).ok_or("".into());
        let (rows, pages) = paged(ask, &["list"], "2", &["data", "rows"], word).unwrap();
        assert_eq!((rows.join(""), pages), ("abc".to_owned(), 2));
        let endless = |_: &[&str]| Ok(answer("", r#""next""#));
        assert!(paged(endless, &["list"], "2", &["data", "rows"], word).is_err());

        let answer = answer("", "null");
        assert_eq!(stated(&answer, "a").as_deref(), Ok("0.0"));
        for id in ["b", "c", "d"] {
            assert!(stated(&answer, id).is_err(), "{id}");
        }
    }

    #[test]
    fn each_part_has_its_step_and_every_refusal_its_code() {
        let script = e2e_script();
        let names: BTreeSet<&str> = script.steps.iter().map(|step| step.name.as_str()).collect();
        assert_eq!(names.len(), script.steps.len(), "a step name is used twice");
        for part in ["bd-043-skeleton", "bd-044-census", "bd-045-release"] {
            assert!(names.contains(part), "{part}");
        }
        for step in &script.steps {
            assert_eq!(
                step.name.starts_with("neg-"),
                step.expect.refusal.is_some() && step.argv[0] == "xtask",
                "{}",
                step.name
            );
        }
    }
}
