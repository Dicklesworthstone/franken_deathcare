//! Deliberately invalid inputs. Only called on fresh, isolated copies.
use super::{ENVELOPE_GOLDENS_RELDIR, inventory::manifest};
use crate::formats::{self, FreezeFormatsOptions};
use fdcare_claim::envelope::EnvelopeError;
use fdcare_core::ids::Digest32;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub(super) const ATLAS: &str = "atlas_gaps.golden.json";
const LAW: &str = "rules_evaluate_09.golden.json";
const LEGACY: &str = "fmt_env_1_legacy_v0_9.golden.json";
const STREAM: &str = "fmt_env_1_stream_item.golden.json";
const SNAPSHOT: &str = "ops_snapshot.golden.json";

pub(super) fn field(case: &str) -> Option<&'static str> {
    Some(match case {
        "missing-pin" | "duplicate-pin" | "conflicting-pin" | "missing-file" | "symlink"
        | "swapped-verb" | "uncertified" | "changed-pin" => ATLAS,
        "unsafe-pin" => "../atlas_gaps.golden.json",
        "unsafe-dir" => "formats.toml#FMT-ENV-1",
        "extra-file" => "unclassified.golden.json",
        "wrong-law-case" => LAW,
        "wrong-legacy" => LEGACY,
        "wrong-stream" => STREAM,
        "wrong-why-code" | "wrong-retry" => ATLAS,
        "stale-snapshot-anchor" => SNAPSHOT,
        "stale-manifest" => "formats.toml#golden_manifest_digest",
        "removed-active" | "proposed-swap" | "name-collision" => "data_gaps.golden.json",
        "inapplicable-anchor" => "ledger_anchor.golden.json",
        _ => return None,
    })
}

fn change_verb(raw: &mut String, name: &str, from: &str, to: &str) -> Result<(), String> {
    let start = raw
        .find(&format!("\nname = \"{name}\"\n"))
        .ok_or("missing verb to mutate")?;
    let row = raw
        .get(start..)
        .ok_or("missing verb boundary")?
        .split("[[verb]]")
        .next()
        .ok_or("missing verb row")?;
    let index = start + row.find(from).ok_or("missing verb field to mutate")?;
    raw.replace_range(index..index + from.len(), to);
    Ok(())
}

pub(super) fn plant(root: &Path, case: &str) -> Result<(), String> {
    let dir = root.join(ENVELOPE_GOLDENS_RELDIR);
    let atlas = dir.join(ATLAS);
    let io = |e: std::io::Error| e.to_string();
    match case {
        "missing-file" => return Ok(()), // omitted while copying
        #[cfg(unix)]
        "symlink" => {
            return std::os::unix::fs::symlink(
                root.join("other.json").canonicalize().map_err(io)?,
                atlas,
            )
            .map_err(io);
        }
        "extra-file" => {
            return fs::copy(atlas, dir.join("unclassified.golden.json"))
                .map(|_| ())
                .map_err(io);
        }
        "removed-active" | "proposed-swap" | "name-collision" | "inapplicable-anchor" => {
            let path = root.join("registries/verbs.toml");
            let mut raw = fs::read_to_string(&path).map_err(io)?;
            let active = "status = \"active\"";
            let proposed = "status = \"proposed\"";
            match case {
                "name-collision" => change_verb(
                    &mut raw,
                    "data status",
                    "name = \"data status\"",
                    "name = \"data-gaps\"",
                )?,
                "inapplicable-anchor" => change_verb(
                    &mut raw,
                    "ledger anchor",
                    "kind = \"admin\"",
                    "kind = \"read\"",
                )?,
                _ => {
                    change_verb(&mut raw, "data gaps", active, proposed)?;
                    if case == "proposed-swap" {
                        change_verb(&mut raw, "ledger anchor", proposed, active)?;
                    }
                }
            }
            return fs::write(path, formats::rewrite_registry_canonical_digest(&raw)?).map_err(io);
        }
        _ => {}
    }
    let path = root.join(formats::FORMATS_REGISTRY_RELPATH);
    let mut raw = fs::read_to_string(&path).map_err(io)?;
    let (_, rows, _) = formats::parse_format_registry(&raw).map_err(|e| e.to_string())?;
    let row = rows
        .iter()
        .find(|r| r.id == "FMT-ENV-1")
        .ok_or("missing envelope registry row")?;
    let mut pins = BTreeMap::new();
    for pin in &row.golden_digests {
        let (key, value) = pin.split_once(':').ok_or("invalid envelope pin")?;
        pins.insert(key.to_owned(), value.to_owned());
    }
    let old_manifest = row
        .golden_manifest_digest
        .as_deref()
        .ok_or("missing manifest")?;
    let entry = format!(
        "\"{ATLAS}:{}\"",
        pins.get(ATLAS).ok_or("missing atlas pin")?
    );
    let zeros = "0".repeat(64);
    match case {
        "missing-pin" => {
            raw = raw.replacen(&format!("{entry},"), "", 1);
            pins.remove(ATLAS);
        }
        "duplicate-pin" | "conflicting-pin" => {
            let other = if case == "duplicate-pin" {
                entry.clone()
            } else {
                format!("\"{ATLAS}:{zeros}\"")
            };
            raw = raw.replacen(&entry, &format!("{other}, {entry}"), 1);
        }
        "unsafe-pin" => {
            let digest = pins.remove(ATLAS).ok_or("missing atlas pin")?;
            pins.insert(format!("../{ATLAS}"), digest);
            raw = raw.replacen(ATLAS, &format!("../{ATLAS}"), 1);
        }
        "unsafe-dir" => raw = raw.replacen(ENVELOPE_GOLDENS_RELDIR, "../envelopes", 1),
        "stale-manifest" => raw = raw.replacen(old_manifest, &zeros, 1),
        "swapped-verb" | "wrong-law-case" | "wrong-legacy" | "wrong-stream" | "wrong-why-code"
        | "wrong-retry" | "stale-snapshot-anchor" | "uncertified" | "changed-pin" => {
            // The diagnostic field for a path-escape plant may itself be a
            // hostile name. Never use a diagnostic as a write destination.
            let (name, dest) = match case {
                "wrong-law-case" => (LAW, dir.join(LAW)),
                "wrong-legacy" => (LEGACY, dir.join(LEGACY)),
                "wrong-stream" => (STREAM, dir.join(STREAM)),
                "stale-snapshot-anchor" => (SNAPSHOT, dir.join(SNAPSHOT)),
                _ => (ATLAS, atlas),
            };
            let digest = match case {
                "changed-pin" => zeros,
                "uncertified" | "wrong-why-code" | "wrong-retry" | "stale-snapshot-anchor" => {
                    let mut data = fs::read_to_string(&dest).map_err(io)?;
                    let start = data
                        .find("\"certificate\":{")
                        .ok_or("missing certificate")?;
                    let end = data.find(",\"data\":").ok_or("missing data")?;
                    if end <= start {
                        return Err("malformed certificate boundary".into());
                    }
                    data.replace_range(start..end, "\"certificate\":null");
                    if case != "uncertified" {
                        // Keep the wire well-formed and freshly sealed even when its content is wrong.
                        let (original, changed) = match case {
                            "stale-snapshot-anchor" => {
                                let prefix = r#""anchor_ref":"AnchorRef:"#;
                                let (_, tail) = data.split_once(prefix).ok_or("missing snapshot reference")?;
                                let (digest, _) = tail.split_once('"').ok_or("unterminated snapshot reference")?;
                                // The genuine S0 reference before operation ownership was journaled.
                                (digest, "72cd747de40859b571b45e2319ca83c52d04d38a6f511be22eac8476653c8c54")
                            }
                            "wrong-retry" => ("\"retryable\":false", "\"retryable\":true"),
                            _ => (
                                r#""fix_cmd":{"verb":"why","argv":["250"]}"#,
                                r#""fix_cmd":{"verb":"why","argv":["235"]}"#,
                            ),
                        };
                        if original == changed || data.matches(original).count() != 1 {
                            return Err("expected exactly one field to change".into());
                        }
                        data = data.replacen(original, changed, 1);
                        let mut env = fdcare_claim::envelope::Envelope::decode_and_verify(
                            data.trim_end(),
                            &Default::default(),
                        )
                        .map_err(|e| e.to_string())?;
                        env.seal_certificate(fdcare_core::kernelctl::DeterminismClass::Exact)
                            .map_err(|e| e.to_string())?;
                        data = env.to_canonical_json() + "\n";
                    }
                    fs::write(&dest, &data).map_err(io)?;
                    Digest32::blake3(data.as_bytes()).to_hex()
                }
                _ => {
                    let replacement = match case {
                        "wrong-law-case" => "rules_evaluate.golden.json",
                        "wrong-legacy" => "why.golden.json",
                        "wrong-stream" => "fmt_env_1_stream_summary.golden.json",
                        _ => "atlas_search.golden.json",
                    };
                    let data = fs::read(dir.join(replacement)).map_err(io)?;
                    fs::write(&dest, &data).map_err(io)?;
                    Digest32::blake3(&data).to_hex()
                }
            };
            raw = raw.replacen(
                &format!("{name}:{}", pins.get(name).ok_or("missing scenario pin")?),
                &format!("{name}:{digest}"),
                1,
            );
            pins.insert(name.to_owned(), digest);
        }
        _ => return Err(format!("unregistered inventory case {case}")),
    }
    // An enclosing digest failure must never stand in for the actual defect.
    if case != "stale-manifest" {
        raw = raw.replacen(old_manifest, &manifest(&pins), 1);
    }
    fs::write(path, formats::rewrite_registry_canonical_digest(&raw)?).map_err(io)
}

pub(super) fn check_both(root: &Path, field: &str, err: &EnvelopeError) -> Result<(), String> {
    let (name, fix) = match err.code() {
        235 => (
            "DigestMismatch",
            "never repaired in place; fdcare ledger verify --cell <cell>",
        ),
        526 => (
            "ContractIncomplete",
            "envelope must satisfy FMT-ENV-1 schema and INV-ENV-3 invariants",
        ),
        other => return Err(format!("unexpected inventory refusal {other}")),
    };
    if err.field().split(':').next() != Some(field) || err.name() != name || err.fix_hint() != fix {
        return Err(format!("expected failure at {field} with fix, got {err}"));
    }
    if field == SNAPSHOT && err.field() != format!("{SNAPSHOT}:data.snapshot.anchor_ref") {
        return Err(format!(
            "expected the stale snapshot reference to fail, got {err}"
        ));
    }
    let opts = FreezeFormatsOptions::default();
    let Err(freeze) = formats::check_frozen_formats(root, &opts) else {
        return Err(format!("inventory defect at {field} passed freeze-formats"));
    };
    if freeze.format_id != "FMT-ENV-1"
        || freeze.rule != "formats.env.inventory"
        || freeze.exit_code != i32::from(err.exit_code())
        || freeze.detail != err.to_string()
    {
        return Err(format!(
            "freeze-formats and check-envelopes disagree for {field}: {freeze} vs {err}"
        ));
    }
    Ok(())
}
