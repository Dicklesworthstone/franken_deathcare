//! `verify <bundle>` (plan §12.6: "offline digests, certificates, witness tokens"; §29.12, §39.1).
//!
//! The only bundle format M0 produces is `FMT-EVIDBUNDLE-1` (`evidence/M0.toml`, written by
//! `xtask evidence-m0 --write`). A bundle lives at `<root>/evidence/<name>.toml` and lists files by
//! their `<root>`-relative path. This verb reads it with the strict TOML reader and canonical
//! digest of `fdcare-core::registry` and recomputes, with no network access:
//! - `[meta].digest`, the canonical digest of the bundle without that key;
//! - the BLAKE3 of every `[[file]]` from its bytes under `<root>`;
//! - the BLAKE3 of every `[[script]]` command;
//! - that every `[[claim]]` and `[[open]]` evidence digest is a listed file's.
//!
//! A changed byte anywhere refuses 235 (`DigestMismatch`); a listed file that is missing refuses
//! 232 (`DanglingReference`), as does evidence citing an unlisted digest. `FMT-EVIDBUNDLE-1` v1 has
//! no certificate or witness-token field, so a bundle carries none to check, and the verb says so.
//! The format's registered decoder is `xtask::evidence`, which the CLI cannot link (layer U never
//! depends on T); the `e2e:m0-reads-core` steps verify a bundle that decoder built.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_cli::verbs::fdcare_cmd;
use fdcare_core::registry::{TomlDocument, TomlValue, canonical_digest, parse_toml};

use super::{
    Ctx, Digest32, Done, JsonValue, Refuse, decision, int, nearest, object, ok_envelope, one_arg,
    s, seal,
};

const SCHEMA: &str = "fdcare.evidence_bundle/1";
const FORMAT: &str = "FMT-EVIDBUNDLE-1";
const TOP_LEVEL: [&str; 5] = ["meta", "file", "script", "claim", "open"];
const FILE_KINDS: [&str; 5] = ["environment", "plan", "record", "schema", "source"];

type Table = BTreeMap<String, TomlValue>;

/// What a verified bundle holds.
#[derive(Debug)]
pub(super) struct Verified {
    pub meta_digest: Digest32,
    pub milestone: String,
    pub plan_part: String,
    pub environment: String,
    pub exit_ready: bool,
    pub files_by_kind: BTreeMap<String, usize>,
    pub scripts: usize,
    pub claims: Vec<(String, String)>,
    pub open: Vec<(String, usize)>,
}

/// `235 DigestMismatch` at `path`. It is terminal and never repaired in place, so the fix explains
/// the code instead of the registered `ledger verify --cell C`, which names no bundle.
fn mismatch(detail: String, path: &str) -> Refuse {
    Refuse::new(235, detail)
        .fix(fdcare_cmd("why", vec!["235".to_owned()]))
        .extra("path", JsonValue::Str(path.to_owned()))
}

fn malformed(detail: impl Into<String>) -> Refuse {
    Refuse::new(346, format!("not a valid {FORMAT} bundle: {}", detail.into()))
}

fn is_hex64(v: &str) -> bool {
    v.len() == 64 && v.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn tables<'a>(doc: &'a TomlDocument, key: &str) -> Result<Vec<&'a Table>, Refuse> {
    match doc.get(key) {
        None => Ok(Vec::new()),
        Some(v) => v
            .as_array()
            .ok_or_else(|| malformed(format!("`{key}` must be an array of tables")))?
            .iter()
            .map(|t| {
                t.as_table()
                    .ok_or_else(|| malformed(format!("a `{key}` entry is not a table")))
            })
            .collect(),
    }
}

fn keys_exactly(t: &Table, what: &str, allowed: &[&str]) -> Result<(), Refuse> {
    if let Some(k) = t.keys().find(|k| !allowed.contains(&k.as_str())) {
        return Err(malformed(format!("{what} has unknown key `{k}`")));
    }
    if let Some(k) = allowed.iter().find(|k| !t.contains_key(**k)) {
        return Err(malformed(format!("{what} lacks `{k}`")));
    }
    Ok(())
}

fn text<'a>(t: &'a Table, what: &str, key: &str) -> Result<&'a str, Refuse> {
    t.get(key)
        .and_then(TomlValue::as_str)
        .ok_or_else(|| malformed(format!("{what}.{key} must be a string")))
}

fn texts<'a>(t: &'a Table, what: &str, key: &str) -> Result<Vec<&'a str>, Refuse> {
    t.get(key)
        .and_then(TomlValue::as_array)
        .ok_or_else(|| malformed(format!("{what}.{key} must be an array")))?
        .iter()
        .map(|v| {
            v.as_str()
                .ok_or_else(|| malformed(format!("{what}.{key} entries must be strings")))
        })
        .collect()
}

fn count(meta: &Table, key: &str) -> Result<usize, Refuse> {
    meta.get(key)
        .and_then(TomlValue::as_usize)
        .ok_or_else(|| malformed(format!("[meta].{key} must be a count")))
}

/// `<root>` of a bundle at `<root>/evidence/<name>.toml`, or `346` naming the expected layout.
pub(super) fn bundle_root(path: &Path) -> Result<PathBuf, Refuse> {
    let parent = path.parent().filter(|p| p.file_name().is_some_and(|n| n == "evidence"));
    parent
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            Refuse::new(
                346,
                format!(
                    "{} is not at <root>/evidence/<name>.toml; a bundle lists its files relative to <root>",
                    path.display()
                ),
            )
        })
}

/// Read the bundle text, or `346` naming the nearest `.toml` file in the same directory.
fn read_bundle(raw: &str, verb: &str) -> Result<String, Refuse> {
    let path = Path::new(raw);
    if let Ok(text) = fs::read_to_string(path) {
        return Ok(text);
    }
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|e| e.path().is_file())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.ends_with(".toml"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Err(match nearest(&name, names.iter().map(String::as_str)) {
        Some(near) => {
            let near_path = path.with_file_name(near).to_string_lossy().into_owned();
            Refuse::new(
                346,
                format!("no readable bundle at '{raw}'; nearest bundle in that directory: {near_path}"),
            )
            .fix(fdcare_cmd(verb, vec![near_path.clone()]))
            .extra("nearest", JsonValue::Str(near_path))
        }
        None => Refuse::new(
            346,
            format!("no readable bundle at '{raw}' and no .toml file beside it"),
        ),
    })
}

/// Check one bundle against the bytes under `root`. Every recomputed digest must equal the
/// recorded one.
#[allow(clippy::too_many_lines)]
pub(super) fn check(bundle: &str, root: &Path) -> Result<Verified, Refuse> {
    let doc = parse_toml(bundle).map_err(|e| malformed(format!("TOML parse error: {e}")))?;
    if let Some(k) = doc.root.keys().find(|k| !TOP_LEVEL.contains(&k.as_str())) {
        return Err(malformed(format!("unknown top-level key `{k}`")));
    }
    let meta = doc
        .get("meta")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| malformed("missing [meta] table"))?;
    keys_exactly(
        meta,
        "[meta]",
        &[
            "schema", "format", "milestone", "plan_part", "criteria", "claims_met",
            "exit_ready", "environment", "digest",
        ],
    )?;
    let (schema, format) = (text_of(meta, "schema")?, text_of(meta, "format")?);
    if schema != SCHEMA || format != FORMAT {
        return Err(malformed(format!(
            "unsupported [meta] schema={schema} format={format}; this verb reads {SCHEMA} ({FORMAT})"
        )));
    }
    let recorded = text_of(meta, "digest")?;
    let environment = text_of(meta, "environment")?;
    if !is_hex64(recorded) || !is_hex64(environment) {
        return Err(malformed("[meta].digest and [meta].environment must be 64 lowercase hex digits"));
    }
    let computed = canonical_digest(&doc);
    if computed.to_hex() != recorded {
        return Err(mismatch(
            format!("bundle [meta].digest records {recorded}; its canonical digest is {}", computed.to_hex()),
            "[meta].digest",
        ));
    }

    let mut listed = BTreeSet::new();
    let mut files_by_kind = BTreeMap::new();
    let mut prev: Option<&str> = None;
    for f in tables(&doc, "file")? {
        keys_exactly(f, "[[file]]", &["path", "kind", "blake3"])?;
        let path = text(f, "[[file]]", "path")?;
        if path.is_empty()
            || path.starts_with('/')
            || path.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
        {
            return Err(malformed(format!("[[file]].path {path:?} is not a normalized relative path")));
        }
        if prev.is_some_and(|p| p >= path) {
            return Err(malformed(format!("[[file]] paths must be sorted and unique; {path:?} follows {prev:?}")));
        }
        prev = Some(path);
        let kind = text(f, "[[file]]", "kind")?;
        if !FILE_KINDS.contains(&kind) {
            return Err(malformed(format!("[[file]] {path}: unknown kind {kind:?}")));
        }
        let recorded = text(f, "[[file]]", "blake3")?;
        if !is_hex64(recorded) {
            return Err(malformed(format!("[[file]] {path}: blake3 must be 64 lowercase hex digits")));
        }
        let bytes = fs::read(root.join(path)).map_err(|e| {
            Refuse::new(232, format!("{path} is listed in the bundle but unreadable: {}", e.kind()))
                .extra("path", JsonValue::Str(path.to_owned()))
        })?;
        let actual = Digest32::blake3(&bytes);
        if actual.to_hex() != recorded {
            return Err(mismatch(
                format!("{path}: the bundle records blake3 {recorded}; the file hashes to {}", actual.to_hex()),
                path,
            ));
        }
        listed.insert(recorded);
        *files_by_kind.entry(kind.to_owned()).or_insert(0) += 1;
    }

    let scripts = tables(&doc, "script")?;
    for sc in &scripts {
        keys_exactly(sc, "[[script]]", &["record", "path", "command", "command_blake3", "log_path"])?;
        let record = text(sc, "[[script]]", "record")?;
        text(sc, "[[script]]", "path")?;
        text(sc, "[[script]]", "log_path")?;
        let command = text(sc, "[[script]]", "command")?;
        let recorded = text(sc, "[[script]]", "command_blake3")?;
        let actual = Digest32::blake3(command.as_bytes());
        if actual.to_hex() != recorded {
            return Err(mismatch(
                format!("[[script]] {record}: command_blake3 records {recorded}; the command hashes to {}", actual.to_hex()),
                &format!("[[script]] {record}"),
            ));
        }
    }

    let mut ids = BTreeSet::new();
    let mut claims = Vec::new();
    let mut open = Vec::new();
    for (key, met) in [("claim", true), ("open", false)] {
        for c in tables(&doc, key)? {
            let what = format!("[[{key}]]");
            if met {
                keys_exactly(c, &what, &["id", "criterion", "status", "evidence"])?;
            } else {
                keys_exactly(c, &what, &["id", "criterion", "evidence", "missing"])?;
            }
            let id = text(c, &what, "id")?;
            text(c, &what, "criterion")?;
            let evidence = texts(c, &what, "evidence")?;
            if met && evidence.is_empty() {
                return Err(malformed(format!("claim {id} cites no evidence")));
            }
            if let Some(d) = evidence.iter().find(|d| !listed.contains(**d)) {
                return Err(Refuse::new(
                    232,
                    format!("{key} {id} cites evidence {d}, which no [[file]] lists"),
                )
                .extra("path", JsonValue::Str(format!("[[{key}]] {id}"))));
            }
            if !ids.insert(id) {
                return Err(malformed(format!("criterion id {id} appears twice")));
            }
            if met {
                claims.push((id.to_owned(), text(c, &what, "status")?.to_owned()));
            } else {
                if texts(c, &what, "missing")?.is_empty() {
                    return Err(malformed(format!("open {id} names nothing missing")));
                }
                open.push((id.to_owned(), texts(c, &what, "missing")?.len()));
            }
        }
    }
    let criteria = count(meta, "criteria")?;
    let claims_met = count(meta, "claims_met")?;
    let exit_ready = meta
        .get("exit_ready")
        .and_then(TomlValue::as_bool)
        .ok_or_else(|| malformed("[meta].exit_ready must be a bool"))?;
    if claims.len() != claims_met || claims.len() + open.len() != criteria || exit_ready != open.is_empty() {
        return Err(malformed(format!(
            "[meta] criteria={criteria} claims_met={claims_met} exit_ready={exit_ready} disagree with {} claims and {} open",
            claims.len(),
            open.len()
        )));
    }
    Ok(Verified {
        meta_digest: computed,
        milestone: text_of(meta, "milestone")?.to_owned(),
        plan_part: text_of(meta, "plan_part")?.to_owned(),
        environment: environment.to_owned(),
        exit_ready,
        files_by_kind,
        scripts: scripts.len(),
        claims,
        open,
    })
}

fn text_of<'a>(meta: &'a Table, key: &str) -> Result<&'a str, Refuse> {
    text(meta, "[meta]", key)
}

pub(super) fn verify(ctx: &Ctx<'_>) -> Result<Done, Refuse> {
    let raw = one_arg(ctx.rest, &ctx.row.name, "<bundle>")?;
    let bundle = read_bundle(raw, &ctx.row.name)?;
    let root = bundle_root(Path::new(raw))?;
    let v = check(&bundle, &root)?;
    let files: usize = v.files_by_kind.values().sum();
    let by_kind = object(
        v.files_by_kind
            .iter()
            .map(|(k, n)| (k.as_str(), int(n)))
            .collect(),
    );
    let criteria: Vec<JsonValue> = v
        .claims
        .iter()
        .map(|(id, status)| object(vec![("id", s(id.as_str())), ("met", JsonValue::Bool(true)), ("status", s(status.as_str()))]))
        .chain(v.open.iter().map(|(id, missing)| {
            object(vec![("id", s(id.as_str())), ("met", JsonValue::Bool(false)), ("missing", int(missing))])
        }))
        .collect();
    let text = format!(
        "{raw}: {FORMAT} verified offline\nmeta digest {}\nfiles {files} recomputed, scripts {}, criteria {} met / {} open\n\
         certificates 0, witness tokens 0 ({FORMAT} v1 carries neither)\n",
        v.meta_digest,
        v.scripts,
        v.claims.len(),
        v.open.len()
    );
    let json = seal(
        ok_envelope(ctx, v.meta_digest)
            .data_extension("verified", JsonValue::Bool(true))
            .data_extension("bundle", s(raw))
            .data_extension("format", s(FORMAT))
            .data_extension("milestone", s(v.milestone.as_str()))
            .data_extension("plan_part", s(v.plan_part.as_str()))
            .data_extension("meta_digest", s(v.meta_digest.to_hex()))
            .data_extension("environment", s(v.environment.as_str()))
            .data_extension("files_verified", int(files))
            .data_extension("files_by_kind", by_kind)
            .data_extension("scripts_verified", int(v.scripts))
            .data_extension("criteria", JsonValue::Array(criteria))
            .data_extension("exit_ready", JsonValue::Bool(v.exit_ready))
            .data_extension("certificates", JsonValue::Array(Vec::new()))
            .data_extension("witness_tokens", JsonValue::Array(Vec::new()))
            .data_extension(
                "carries",
                s("FMT-EVIDBUNDLE-1 v1 has no certificate or witness-token field; no M0 format bundles them"),
            )
            .data_extension("network", s("none")),
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &ctx.row.name,
            "verified",
            &[
                ("meta_digest", v.meta_digest.to_hex()),
                ("files", files.to_string()),
                ("scripts", v.scripts.to_string()),
            ],
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory under `target/test-tmp` holding `<root>/evidence/` and the listed files.
    fn sandbox(tag: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!(
                "reference-read-bundle-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        fs::create_dir_all(dir.join("evidence")).unwrap();
        fs::create_dir_all(dir.join("planning")).unwrap();
        fs::write(dir.join("Cargo.lock"), b"lock").unwrap();
        fs::write(dir.join("planning/P7.md"), b"plan").unwrap();
        dir
    }

    fn b3(bytes: &[u8]) -> String {
        Digest32::blake3(bytes).to_hex()
    }

    /// A two-file, one-script, one-claim, one-open bundle whose `[meta].digest` is recomputed
    /// after `edit` changes its text.
    fn bundle(edit: impl Fn(String) -> String) -> String {
        let plan = b3(b"plan");
        let body = format!(
            "[meta]\nschema = \"{SCHEMA}\"\nformat = \"{FORMAT}\"\nmilestone = \"M0\"\nplan_part = \"planning/P7.md\"\n\
             criteria = 2\nclaims_met = 1\nexit_ready = false\nenvironment = \"{env}\"\ndigest = \"{zero}\"\n\n\
             [[file]]\npath = \"Cargo.lock\"\nkind = \"environment\"\nblake3 = \"{lock}\"\n\n\
             [[file]]\npath = \"planning/P7.md\"\nkind = \"plan\"\nblake3 = \"{plan}\"\n\n\
             [[script]]\nrecord = \"GATE-X\"\npath = \"gate_records/GATE-X.toml\"\ncommand = \"cargo test\"\ncommand_blake3 = \"{cmd}\"\nlog_path = \"\"\n\n\
             [[claim]]\nid = \"EXIT-M0-1\"\ncriterion = \"c\"\nstatus = \"ContractTested\"\nevidence = [\"{plan}\"]\n\n\
             [[open]]\nid = \"EXIT-M0-2\"\ncriterion = \"d\"\nevidence = []\nmissing = [\"a record\"]\n",
            env = b3(b"environment"),
            zero = "0".repeat(64),
            lock = b3(b"lock"),
            cmd = b3(b"cargo test"),
        );
        let body = edit(body);
        let digest = canonical_digest(&parse_toml(&body).unwrap()).to_hex();
        body.replacen(&"0".repeat(64), &digest, 1)
    }

    #[test]
    fn a_consistent_bundle_verifies_every_digest() {
        let root = sandbox("ok");
        let v = check(&bundle(|b| b), &root).unwrap();
        assert_eq!(v.files_by_kind.values().sum::<usize>(), 2);
        assert_eq!(v.scripts, 1);
        assert_eq!(v.claims, vec![("EXIT-M0-1".to_owned(), "ContractTested".to_owned())]);
        assert_eq!(v.open, vec![("EXIT-M0-2".to_owned(), 1)]);
    }

    #[test]
    fn a_changed_byte_in_a_listed_file_refuses_235() {
        let root = sandbox("file");
        fs::write(root.join("planning/P7.md"), b"plaN").unwrap();
        let refuse = check(&bundle(|b| b), &root).unwrap_err();
        assert_eq!(refuse.code, 235);
        assert_eq!(refuse.extra.unwrap().1, JsonValue::Str("planning/P7.md".to_owned()));
    }

    #[test]
    fn a_changed_byte_in_the_bundle_refuses_235() {
        let root = sandbox("meta");
        let tampered = bundle(|b| b).replacen("criterion = \"c\"", "criterion = \"C\"", 1);
        assert_eq!(check(&tampered, &root).unwrap_err().code, 235);
    }

    #[test]
    fn a_script_whose_command_was_changed_refuses_235() {
        let root = sandbox("script");
        let edited = bundle(|b| b.replacen("command = \"cargo test\"", "command = \"cargo tesT\"", 1));
        let refuse = check(&edited, &root).unwrap_err();
        assert_eq!(refuse.code, 235);
        assert!(refuse.detail.contains("GATE-X"));
    }

    #[test]
    fn a_missing_listed_file_and_unlisted_evidence_refuse_232() {
        let root = sandbox("missing");
        let missing = bundle(|b| b.replace("planning/P7.md", "planning/P8.md"));
        assert_eq!(check(&missing, &root).unwrap_err().code, 232);
        let unlisted = bundle(|b| b.replacen("evidence = []", &format!("evidence = [\"{}\"]", b3(b"x")), 1));
        let refuse = check(&unlisted, &root).unwrap_err();
        assert_eq!(refuse.code, 232);
        assert!(refuse.detail.contains("EXIT-M0-2"));
    }

    #[test]
    fn malformed_bundles_refuse_346() {
        let root = sandbox("malformed");
        let cases: [(&str, String); 6] = [
            ("parse", "[meta\n".to_owned()),
            ("version", bundle(|b| b.replace(SCHEMA, "fdcare.evidence_bundle/2"))),
            ("top-level", bundle(|b| format!("{b}\n[[witness]]\nid = \"w\"\n"))),
            ("path", bundle(|b| b.replace("path = \"Cargo.lock\"", "path = \"../Cargo.lock\""))),
            ("kind", bundle(|b| b.replace("kind = \"plan\"", "kind = \"other\""))),
            ("counts", bundle(|b| b.replace("claims_met = 1", "claims_met = 2"))),
        ];
        for (name, text) in cases {
            assert_eq!(check(&text, &root).unwrap_err().code, 346, "{name}");
        }
    }

    #[test]
    fn bundle_paths_must_sit_in_an_evidence_directory_and_unknown_ones_name_the_nearest() {
        assert_eq!(bundle_root(Path::new("x/evidence/M0.toml")).unwrap(), PathBuf::from("x"));
        assert_eq!(bundle_root(Path::new("x/M0.toml")).unwrap_err().code, 346);
        let root = sandbox("nearest");
        fs::write(root.join("evidence/M0.toml"), bundle(|b| b)).unwrap();
        let raw = root.join("evidence/M1.toml").to_string_lossy().into_owned();
        let refuse = read_bundle(&raw, "verify").unwrap_err();
        assert_eq!(refuse.code, 346);
        let near = root.join("evidence/M0.toml").to_string_lossy().into_owned();
        assert_eq!(refuse.fix.unwrap().argv, vec![near]);
        let lone = root.join("planning/none.toml").to_string_lossy().into_owned();
        let refuse = read_bundle(&lone, "verify").unwrap_err();
        assert_eq!(refuse.code, 346);
        assert!(refuse.fix.is_none());
    }
}
