//! BD-058 ledger reads over a provisioned partition (plan §12.6).
//!
//! `ledger verify`, `cas get`, `cas verify`, `cert show` and `replay <certificate>` open the bound
//! world's partition read-only and leave every check to `fdcare-ledger`: the CRC, chain and MAC
//! audit (`verify_cell`), CAS digest and chunk verification (`read_cas_verified`,
//! `verify_stored_cas_body`), `FMT-CERT-1` decoding and certified replay (`replay::certified`).
//! `ledger anchor` is operator kind and is not admitted at M0: its `registries/verbs.toml` row
//! stays `proposed`, so the shared allowlist path refuses it (`524`) before any handler runs.
//!
//! Each decision point appends trace lines after the `cli_dispatch` line: the ledger's own
//! events plus one `ledger_read_decision` line. They carry ids, digests and counts only.

use std::fmt::Write as _;

use fdcare_cli::verbs::{damerau_levenshtein, fdcare_cmd};
use fdcare_core::ids::WorldRef;
use fdcare_core::kernelctl::KernelRegistry;
use fdcare_core::refusal::CommandTemplate;
use fdcare_ledger::cas::{read_cas_verified, verify_stored_cas_body};
use fdcare_ledger::cert::{CertRefusal, Certificate};
use fdcare_ledger::ledger::{
    Anchor, CellId, LedgerReader, LedgerRefusal, Store, VecTraceSink, verify_cell,
};
use fdcare_ledger::replay::certified::{
    CertifiedReplayRefusal, read_certificate, replay_certificate,
};
use fdcare_runtime::filesystem::FilesystemStore;

use super::store_read::{ReadError, clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    Locator, Milestone, NextAction, ParsedArgs, Path, RaiseContext, RefusalBasis, RefusalCode,
    VerbRow, WorldKind, build_refusal_cli_result, escape_json, format_trace, fs,
};

/// Object bytes `cas get` returns, at most; longer objects report `content_truncated`.
const MAX_CONTENT_BYTES: usize = 4096;

/// Label for CAS reads that no ledger cell owns. It only reaches refusal text we replace.
const UNCELLED: CellId = CellId::Quarantine;

const EMBEDDED_KERNELS: &str = include_str!("../../../registries/kernels.toml");
const EMBEDDED_LIFTS: &str = include_str!("../../../registries/lifts.toml");

/// A refusal on its way to the catalogue, with an optional concrete fix and extra data
/// (boxed, so the `Err` side of every read stays small).
struct Refuse {
    code: u16,
    detail: String,
    fix: Option<Box<CommandTemplate>>,
    extra: Option<Box<(&'static str, JsonValue)>>,
}

impl Refuse {
    fn new(code: u16, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
            fix: None,
            extra: None,
        }
    }

    fn fix(mut self, cmd: CommandTemplate) -> Self {
        self.fix = Some(Box::new(cmd));
        self
    }

    fn extra(mut self, key: &'static str, value: JsonValue) -> Self {
        self.extra = Some(Box::new((key, value)));
        self
    }
}

impl From<ReadError> for Refuse {
    fn from(ReadError(code, detail): ReadError) -> Self {
        Self::new(code, detail)
    }
}

/// Keep a ledger refusal's own code. A digest mismatch reports its detail without the cell label.
fn ledger(e: LedgerRefusal) -> Refuse {
    match e {
        LedgerRefusal::DigestMismatch { detail, .. } => Refuse::new(235, detail),
        other => Refuse::new(other.code(), other.to_string()),
    }
}

/// A verified read: the envelope, the plain-text rendering and the decision trace line.
struct Done {
    json: String,
    text: String,
    decision: String,
}

pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    let mut sink = VecTraceSink::new();
    let outcome = match row.id.as_str() {
        "verb-ledger-verify" => ledger_verify(row, rest, parsed, env, &mut sink),
        "verb-cas-get" => cas_read(row, rest, parsed, env, &mut sink, true),
        "verb-cas-verify" => cas_read(row, rest, parsed, env, &mut sink, false),
        "verb-cert-show" => cert_show(row, rest, parsed, env, &mut sink),
        _ => replay(row, rest, parsed, env, &mut sink),
    };
    let mut trace_tail = String::new();
    for event in &sink.events {
        trace_tail.push('\n');
        trace_tail.push_str(&event.to_jsonl());
    }
    match outcome {
        Ok(done) => CliResult {
            exit_code: 0,
            stdout: if parsed.json_mode { done.json } else { done.text },
            stderr: String::new(),
            trace_event: format!(
                "{}{trace_tail}\n{}",
                format_trace(
                    &row.name,
                    0,
                    None,
                    None,
                    &parsed.world_id,
                    regs.catalog.refusals_digest(),
                ),
                done.decision
            ),
        },
        Err(refuse) => {
            let code = RefusalCode::new(refuse.code).expect("ledger read refusal codes are valid");
            let refusal = regs
                .catalog
                .raise(
                    code,
                    RaiseContext::new(
                        refuse.detail,
                        Locator::resource("ledger", &row.name),
                        RefusalBasis::EpistemicRule {
                            rule: "plan-12.6".to_owned(),
                        },
                    ),
                )
                .expect("ledger read refusal codes are active");
            let mut result = build_refusal_cli_result(
                &regs.catalog,
                &row.name,
                Some(&parsed.world_id),
                as_of,
                &refusal,
                refuse.fix.map(|fix| *fix),
                parsed.json_mode,
                refuse.extra.map(|extra| *extra),
            );
            let decision = decision(
                &row.name,
                "refused",
                &[("code", format!("FDCARE-REF-{:03}", refuse.code))],
            );
            result.trace_event = format!("{}{trace_tail}\n{decision}", result.trace_event);
            result
        }
    }
}

fn bound<'a>(parsed: &'a ParsedArgs, verb: &str) -> Result<&'a WorldRef, Refuse> {
    parsed
        .bound_world
        .as_ref()
        .map(|bound| bound.world())
        .ok_or_else(|| Refuse::new(345, format!("{verb} requires a bound world")))
}

fn one_arg<'a>(rest: &'a [String], verb: &str, placeholder: &str) -> Result<&'a str, Refuse> {
    match rest {
        [one] => Ok(one),
        [] => Err(Refuse::new(
            346,
            format!("missing {placeholder}; usage: `fdcare {verb} {placeholder} [--json]`"),
        )),
        _ => Err(Refuse::new(
            346,
            format!("unexpected extra arguments; usage: `fdcare {verb} {placeholder} [--json]`"),
        )),
    }
}

/// The candidate closest to `query` by Damerau-Levenshtein distance (ties: first in order).
fn nearest<'a>(query: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    candidates
        .into_iter()
        .map(|c| (damerau_levenshtein(query, c), c))
        .min_by_key(|&(distance, _)| distance)
        .map(|(_, c)| c)
}

/// Resolve `--cell` to a provisioned cell, or refuse `346` naming the nearest one (`618` sealed).
fn resolve_cell(raw: &str, provisioned: &[CellId], verb: &str) -> Result<CellId, Refuse> {
    let parsed = match CellId::parse(raw) {
        Err(e @ LedgerRefusal::SealedCellForbidden { .. }) => {
            return Err(Refuse::new(e.code(), e.to_string()));
        }
        Err(_) => None,
        Ok(cell) => Some(cell),
    };
    if let Some(cell) = parsed.filter(|cell| provisioned.contains(cell)) {
        return Ok(cell);
    }
    let query = raw.trim().to_ascii_uppercase();
    let ids: Vec<&str> = provisioned.iter().map(|c| c.canonical_id()).collect();
    let near = nearest(&query, ids.iter().copied());
    let reason = if parsed.is_some() {
        "that cell is not provisioned in this partition"
    } else {
        "unknown ledger cell"
    };
    Err(match near {
        Some(cell) => Refuse::new(346, format!("{reason}; nearest provisioned cell: {cell}"))
            .fix(fdcare_cmd(verb, vec!["--cell".to_owned(), cell.to_owned()]))
            .extra("nearest", JsonValue::Str(cell.to_owned())),
        None => Refuse::new(346, format!("{reason}; this partition has no provisioned cells")),
    })
}

/// Resolve a 64-hex CAS digest that is stored here, or refuse `346` naming the nearest stored
/// digest that `accept` admits.
fn stored_digest(
    store: &FilesystemStore,
    world: &WorldRef,
    raw: &str,
    verb: &str,
    what: &str,
    accept: impl Fn(&FilesystemStore, Digest32) -> bool,
) -> Result<Digest32, Refuse> {
    let kind = world.kind();
    let parsed = Digest32::from_hex(raw.trim()).ok();
    if let Some(digest) = parsed
        && store.read_cas_object(kind, digest).map_err(ledger)?.is_some()
        && accept(store, digest)
    {
        return Ok(digest);
    }
    let stored: Vec<String> = store
        .list_cas_digests(kind)
        .map_err(ledger)?
        .into_iter()
        .filter(|d| accept(store, *d))
        .map(|d| d.to_hex())
        .collect();
    let query = raw.trim().to_ascii_lowercase();
    let reason = match parsed {
        None => format!("argument is not a 64-hex digest of a stored {what}"),
        Some(_) => format!("no stored {what} has that digest"),
    };
    Err(match nearest(&query, stored.iter().map(String::as_str)) {
        Some(near) => Refuse::new(346, format!("{reason}; nearest stored {what}: {near}"))
            .fix(fdcare_cmd(verb, vec![near.to_owned()]))
            .extra("nearest", JsonValue::Str(near.to_owned())),
        None => Refuse::new(346, format!("{reason}; this partition stores none"))
            .fix(fdcare_cmd("ledger head", Vec::new())),
    })
}

fn is_certificate(store: &FilesystemStore, kind: WorldKind, d: Digest32) -> bool {
    matches!(read_certificate(store, kind, d), Ok(Some(_)))
}

fn heads(anchor: &Anchor) -> Vec<AnchorHead> {
    anchor
        .0
        .iter()
        .map(|(cell, seq, digest)| AnchorHead {
            cell: cell.canonical_id().to_owned(),
            seq: *seq,
            digest: digest.to_hex(),
        })
        .collect()
}

/// Counts travel as decimal strings: envelope data carries no bare numbers (`INV-ENV-2`).
fn int(v: u64) -> JsonValue {
    JsonValue::Str(v.to_string())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn object(fields: Vec<(&str, JsonValue)>) -> JsonValue {
    let mut obj = JsonObject::new();
    for (k, v) in fields {
        obj.insert(k, v);
    }
    JsonValue::Object(obj)
}

fn decision(verb: &str, outcome: &str, fields: &[(&str, String)]) -> String {
    let mut line = format!(
        "{{\"event\":\"ledger_read_decision\",\"verb\":\"{}\",\"decision\":\"{}\"",
        escape_json(verb),
        escape_json(outcome)
    );
    for (key, value) in fields {
        let _ = write!(line, ",\"{}\":\"{}\"", escape_json(key), escape_json(value));
    }
    line.push('}');
    line
}

/// Builder for an `Ok` envelope over the bound world's partition.
fn ok_envelope(
    row: &VerbRow,
    world: &WorldRef,
    store: &FilesystemStore,
    anchor: EnvelopeAnchor,
) -> EnvelopeBuilder {
    EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld {
            kind: world.kind(),
            instance: world.instance().as_str().to_owned(),
            tenant: Some(store.identity().tenant().as_str().to_owned()),
        })
        .anchor(anchor)
}

fn seal(builder: EnvelopeBuilder) -> Result<String, Refuse> {
    let envelope = builder
        .seal(DeterminismClass::Exact)
        .build()
        .map_err(|e| Refuse::new(e.code(), e.to_string()))?;
    Ok(format!("{}\n", envelope.to_canonical_json()))
}

/// The partition's current dependency-closed anchor over every provisioned cell.
fn closed_anchor(
    store: &mut FilesystemStore,
    world: &WorldRef,
    cells: &[CellId],
    sink: &mut VecTraceSink,
) -> Result<Anchor, Refuse> {
    LedgerReader::new(world.kind())
        .snapshot_closed_anchor(store, cells, sink)
        .map_err(ledger)
}

fn ledger_verify(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    env: &CliEnv,
    sink: &mut VecTraceSink,
) -> Result<Done, Refuse> {
    if !rest.is_empty() {
        return Err(Refuse::new(
            346,
            "ledger verify takes no arguments; scope it with --cell <cell>",
        )
        .fix(fdcare_cmd(&row.name, Vec::new())));
    }
    let world = bound(parsed, &row.name)?;
    let kind = world.kind();
    let (_, as_of) = clock(env)?;
    let (mut store, provisioned) = read_store(env, world)?;
    let cells = match parsed.cell.as_deref() {
        Some(raw) => vec![resolve_cell(raw, &provisioned, &row.name)?],
        None => provisioned,
    };
    let mut anchor_heads = Vec::new();
    let mut reports = Vec::new();
    let mut empty = Vec::new();
    let mut text = String::new();
    let mut records_total = 0u64;
    for &cell in &cells {
        let epoch = store.active_epoch(kind, cell).map_err(ledger)?.unwrap_or(0);
        let report = verify_cell(&mut store, kind, cell, epoch, sink).map_err(|e| {
            ledger(e).fix(fdcare_cmd(
                &row.name,
                vec!["--cell".to_owned(), cell.canonical_id().to_owned()],
            ))
        })?;
        records_total = records_total.saturating_add(report.record_count);
        let id = cell.canonical_id();
        let (head_seq, head_digest, head_epoch) = match &report.head {
            Some(head) => {
                anchor_heads.push(AnchorHead {
                    cell: id.to_owned(),
                    seq: head.seq,
                    digest: head.digest.to_hex(),
                });
                let _ = writeln!(
                    text,
                    "{id}  verified  head {} {}  records {}  segments {}",
                    head.seq, head.digest, report.record_count, report.segment_count
                );
                (int(head.seq), JsonValue::Str(head.digest.to_hex()), int(head.epoch))
            }
            None => {
                empty.push(JsonValue::Str(id.to_owned()));
                let _ = writeln!(text, "{id}  verified  empty");
                (JsonValue::Null, JsonValue::Null, int(epoch))
            }
        };
        reports.push(object(vec![
            ("cell", JsonValue::Str(id.to_owned())),
            ("epoch", head_epoch),
            ("head_seq", head_seq),
            ("head_digest", head_digest),
            ("record_count", int(report.record_count)),
            ("segment_count", int(report.segment_count as u64)),
            (
                "segment_version",
                report
                    .segment_version
                    .map_or(JsonValue::Null, |v| int(u64::from(v))),
            ),
            (
                "uncommitted_tail_bytes",
                int(report.uncommitted_tail_bytes as u64),
            ),
        ]));
    }
    let json = seal(
        ok_envelope(
            row,
            world,
            &store,
            EnvelopeAnchor {
                heads: anchor_heads,
                as_of: Some(as_of),
                freshness: AnchorFreshness::Current,
            },
        )
        .data_extension("verified", JsonValue::Bool(true))
        .data_extension("cells", JsonValue::Array(reports))
        .data_extension("empty_cells", JsonValue::Array(empty)),
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &row.name,
            "verified",
            &[
                ("cells", cells.len().to_string()),
                ("records", records_total.to_string()),
            ],
        ),
    })
}

fn cas_read(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    env: &CliEnv,
    sink: &mut VecTraceSink,
    with_bytes: bool,
) -> Result<Done, Refuse> {
    let world = bound(parsed, &row.name)?;
    let raw = one_arg(rest, &row.name, "<digest>")?;
    let kind = world.kind();
    let (_, as_of) = clock(env)?;
    let (mut store, cells) = read_store(env, world)?;
    let digest = stored_digest(&store, world, raw, &row.name, "CAS object", |_, _| true)?;
    let anchor = closed_anchor(&mut store, world, &cells, sink)?;
    let corrupt = |e: LedgerRefusal| ledger(e).fix(fdcare_cmd("ledger verify", Vec::new()));
    let envelope = ok_envelope(
        row,
        world,
        &store,
        EnvelopeAnchor {
            heads: heads(&anchor),
            as_of: Some(as_of),
            freshness: AnchorFreshness::Current,
        },
    )
    .data_extension("digest", JsonValue::Str(digest.to_hex()))
    .data_extension("verified", JsonValue::Bool(true));
    if with_bytes {
        let bytes = read_cas_verified(&store, kind, UNCELLED, digest).map_err(corrupt)?;
        let shown = &bytes[..bytes.len().min(MAX_CONTENT_BYTES)];
        let json = seal(
            envelope
                .data_extension("bytes", int(bytes.len() as u64))
                .data_extension("content_bytes_shown", int(shown.len() as u64))
                .data_extension(
                    "content_truncated",
                    JsonValue::Bool(shown.len() < bytes.len()),
                )
                .untrusted_text("content_hex", hex(shown)),
        )?;
        Ok(Done {
            json,
            text: format!("{digest}  verified  {} bytes\n{}\n", bytes.len(), hex(shown)),
            decision: decision(
                &row.name,
                "verified",
                &[
                    ("digest", digest.to_hex()),
                    ("bytes", bytes.len().to_string()),
                ],
            ),
        })
    } else {
        let len = verify_stored_cas_body(&store, kind, UNCELLED, digest).map_err(corrupt)?;
        let json = seal(envelope.data_extension("bytes", int(len)))?;
        Ok(Done {
            json,
            text: format!("{digest}  verified  {len} bytes\n"),
            decision: decision(
                &row.name,
                "verified",
                &[("digest", digest.to_hex()), ("bytes", len.to_string())],
            ),
        })
    }
}

/// Read the certificate a `cert show`/`replay` argument names, refusing `346` with the nearest one.
fn certificate(
    store: &FilesystemStore,
    world: &WorldRef,
    raw: &str,
    verb: &str,
) -> Result<(Digest32, Certificate), Refuse> {
    let kind = world.kind();
    let digest = stored_digest(store, world, raw, verb, "certificate", |s, d| {
        is_certificate(s, kind, d)
    })?;
    match read_certificate(store, kind, digest) {
        Ok(Some(cert)) => Ok((digest, cert)),
        Ok(None) => Err(Refuse::new(232, format!("certificate {digest} is no longer stored"))),
        Err(e) => Err(certified(e, digest)),
    }
}

/// Map a certified-replay refusal onto its catalogue code and a concrete next step.
fn certified(e: CertifiedReplayRefusal, cert: Digest32) -> Refuse {
    let show = || fdcare_cmd("cert show", vec![cert.to_hex()]);
    match e {
        CertifiedReplayRefusal::Ledger(LedgerRefusal::ReplayDivergence {
            kernel_id,
            class,
            expected,
            actual,
        }) => Refuse::new(
            236,
            format!(
                "replay diverged: kernels {kernel_id} (class {class}) produced {actual}; \
                 certificate {cert} records {expected}"
            ),
        )
        .fix(show())
        .extra(
            "replay",
            object(vec![
                ("result", JsonValue::Str("diverged".to_owned())),
                ("certificate", JsonValue::Str(cert.to_hex())),
                ("kernels", JsonValue::Str(kernel_id)),
                ("class", JsonValue::Str(class.as_str().to_owned())),
                ("expected", JsonValue::Str(expected.to_hex())),
                ("actual", JsonValue::Str(actual.to_hex())),
            ]),
        ),
        CertifiedReplayRefusal::Ledger(other) => {
            ledger(other).fix(fdcare_cmd("ledger verify", Vec::new()))
        }
        CertifiedReplayRefusal::AnchorUnavailable { anchor } => Refuse::new(
            232,
            format!("certified anchor {anchor} is not stored in this partition"),
        )
        .fix(fdcare_cmd("ledger head", Vec::new())),
        CertifiedReplayRefusal::Kernel(k) => {
            Refuse::new(k.refusal_code().unwrap_or(242), k.to_string()).fix(show())
        }
        CertifiedReplayRefusal::Certificate(c @ CertRefusal::DeterminismClassInsufficient { .. }) => {
            Refuse::new(241, c.to_string()).fix(show())
        }
        CertifiedReplayRefusal::Certificate(c) => {
            Refuse::new(346, format!("stored object {cert} is not a valid certificate: {c}"))
        }
        CertifiedReplayRefusal::NotLedgerReplay { detail } => Refuse::new(
            346,
            format!("certificate {cert} does not describe a ledger replay: {detail}"),
        )
        .fix(show()),
    }
}

fn kernel_registry(env: &CliEnv) -> Result<KernelRegistry, Refuse> {
    let invalid = |e: fdcare_core::kernelctl::KernelCtlRefusal| {
        Refuse::new(242, format!("registries/kernels.toml did not load: {e}"))
    };
    if let Some(dir) = env.get("FDCARE_REGISTRIES_DIR") {
        let dir = Path::new(dir);
        if let (Ok(kernels), Ok(lifts)) = (
            fs::read_to_string(dir.join("kernels.toml")),
            fs::read_to_string(dir.join("lifts.toml")),
        ) {
            return KernelRegistry::from_toml(&kernels, &lifts, Milestone::M0).map_err(invalid);
        }
    }
    KernelRegistry::from_toml(EMBEDDED_KERNELS, EMBEDDED_LIFTS, Milestone::M0).map_err(invalid)
}

fn cert_show(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    env: &CliEnv,
    sink: &mut VecTraceSink,
) -> Result<Done, Refuse> {
    let world = bound(parsed, &row.name)?;
    let raw = one_arg(rest, &row.name, "<digest>")?;
    let (_, as_of) = clock(env)?;
    let (mut store, cells) = read_store(env, world)?;
    let (digest, cert) = certificate(&store, world, raw, &row.name)?;
    let binding = cert
        .certificate_digest()
        .map_err(|e| certified(CertifiedReplayRefusal::Certificate(e), digest))?;
    let anchor = closed_anchor(&mut store, world, &cells, sink)?;
    let hexes = |ds: &[Digest32]| JsonValue::Array(ds.iter().map(|d| JsonValue::Str(d.to_hex())).collect());
    let kernels = cert
        .kernels
        .iter()
        .map(|k| {
            object(vec![
                ("id", JsonValue::Str(k.id.as_str().to_owned())),
                ("closure", JsonValue::Str(k.closure.to_hex())),
            ])
        })
        .collect();
    let mut text = format!(
        "certificate {digest}\nbinding {binding}\nclass {}\noutput {}\n",
        cert.class, cert.output
    );
    for input in &cert.inputs {
        let _ = writeln!(text, "input {input}");
    }
    for k in &cert.kernels {
        let _ = writeln!(text, "kernel {} {}", k.id.as_str(), k.closure);
    }
    let json = seal(
        ok_envelope(
            row,
            world,
            &store,
            EnvelopeAnchor {
                heads: heads(&anchor),
                as_of: Some(as_of),
                freshness: AnchorFreshness::Current,
            },
        )
        .data_extension("certificate", JsonValue::Str(digest.to_hex()))
        .data_extension("certificate_digest", JsonValue::Str(binding.to_hex()))
        .data_extension("inputs", hexes(&cert.inputs))
        .data_extension("code_rev", JsonValue::Str(cert.code_rev.as_str().to_owned()))
        .data_extension("toolchain", JsonValue::Str(cert.toolchain.as_str().to_owned()))
        .data_extension("target", JsonValue::Str(cert.target.as_str().to_owned()))
        .data_extension("seed_plan", JsonValue::Str(cert.seed_plan.as_str().to_owned()))
        .data_extension("class", JsonValue::Str(cert.class.as_str().to_owned()))
        .data_extension("kernels", JsonValue::Array(kernels))
        .data_extension("output", JsonValue::Str(cert.output.to_hex()))
        .add_next_action(NextAction {
            command: fdcare_cmd("replay", vec![digest.to_hex()]),
            why: "re-run this certificate at its anchor and compare outputs".to_owned(),
            requires: "none".to_owned(),
        }),
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &row.name,
            "decoded",
            &[
                ("certificate", digest.to_hex()),
                ("class", cert.class.as_str().to_owned()),
            ],
        ),
    })
}

fn replay(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    env: &CliEnv,
    sink: &mut VecTraceSink,
) -> Result<Done, Refuse> {
    let world = bound(parsed, &row.name)?;
    let raw = one_arg(rest, &row.name, "<certificate>")?;
    let kind = world.kind();
    let (_, as_of) = clock(env)?;
    let registry = kernel_registry(env)?;
    let (mut store, cells) = read_store(env, world)?;
    let (digest, cert) = certificate(&store, world, raw, &row.name)?;
    let current = closed_anchor(&mut store, world, &cells, sink)?;
    let result = replay_certificate(&mut store, kind, &cert, &registry, sink)
        .map_err(|e| certified(e, digest))?;
    let is_current = result
        .high_water_mark
        .0
        .iter()
        .all(|&(cell, seq, d)| current.hwm(cell) == Some((seq, d)));
    let kernels = result
        .kernel_digests
        .iter()
        .map(|k| {
            object(vec![
                ("id", JsonValue::Str(k.kernel_id.as_str().to_owned())),
                ("class", JsonValue::Str(k.determinism_class.as_str().to_owned())),
                ("state_digest", JsonValue::Str(k.state_digest.to_hex())),
            ])
        })
        .collect();
    let json = seal(
        ok_envelope(
            row,
            world,
            &store,
            EnvelopeAnchor {
                heads: heads(&result.high_water_mark),
                as_of: Some(as_of),
                freshness: if is_current {
                    AnchorFreshness::Current
                } else {
                    AnchorFreshness::Stale
                },
            },
        )
        .data_extension("result", JsonValue::Str("match".to_owned()))
        .data_extension("certificate", JsonValue::Str(digest.to_hex()))
        .data_extension("anchor_ref", JsonValue::Str(result.anchor_ref.to_string()))
        .data_extension("anchor_is_current", JsonValue::Bool(is_current))
        .data_extension("replayed_records", int(result.replayed_records))
        .data_extension("class", JsonValue::Str(cert.class.as_str().to_owned()))
        .data_extension("kernels", JsonValue::Array(kernels))
        .data_extension("output", JsonValue::Str(result.combined_digest.to_hex())),
    )?;
    Ok(Done {
        json,
        text: format!(
            "match  {digest}  output {}  records {}\n",
            result.combined_digest, result.replayed_records
        ),
        decision: decision(
            &row.name,
            "match",
            &[
                ("certificate", digest.to_hex()),
                ("output", result.combined_digest.to_hex()),
            ],
        ),
    })
}
