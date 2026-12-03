//! `fdcare key show <id>` read handler (plan §9.5–§9.6, `G-KEY`, `INV-ID-2`, `BD-061`).
//!
//! Reports key-space classification and registered cross-tenant bridge policy without ever
//! emitting a salt, a sealer-only `WorldDecedentKey`, a raw `TagDigest` value, or private key
//! material on stdout, stderr, or the decision trace log.

use std::fmt::Write as _;

use fdcare_cli::verbs::{damerau_levenshtein, fdcare_cmd};
use fdcare_core::refusal::CommandTemplate;

use super::{
    CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32, EnvelopeBuilder, EnvelopeStatus,
    EnvelopeWorld, JsonObject, JsonValue, Locator, ParsedArgs, RaiseContext, RefusalBasis,
    RefusalCode, VerbRow, build_refusal_cli_result, envelope_world, escape_json, format_trace,
    make_anchor,
};

const KNOWN_QUERY_CANDIDATES: &[&str] = &[
    "active",
    "TenantDecedentKey",
    "TenantPartyKey",
    "AtlasOpaque",
    "RegisterId",
];

struct Refuse {
    code: u16,
    detail: String,
    fix: Option<CommandTemplate>,
    extra: Option<(&'static str, JsonValue)>,
}

struct Done {
    json: String,
    text: String,
    decision: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ClassifiedSpace {
    TenantDecedent,
    TenantParty,
    AtlasOpaque,
    RegisterId,
}

impl ClassifiedSpace {
    const fn name(self) -> &'static str {
        match self {
            Self::TenantDecedent => "TenantDecedentKey",
            Self::TenantParty => "TenantPartyKey",
            Self::AtlasOpaque => "AtlasOpaque",
            Self::RegisterId => "RegisterId",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::TenantDecedent => "protected-pseudonymous",
            Self::TenantParty => "tenant-scoped-party",
            Self::AtlasOpaque => "atlas-opaque-non-pii",
            Self::RegisterId => "world-register-opaque",
        }
    }

    const fn bridge_policy(self) -> &'static str {
        match self {
            Self::TenantDecedent => {
                "cross-tenant join requires a registered TransferReceipt; joins without one refuse 246"
            }
            Self::TenantParty => {
                "crosses no tenant boundary even with a TransferReceipt (246)"
            }
            Self::AtlasOpaque => {
                "T0/T1/ODbL non-PII atlas join boundary; never links directly to TenantDecedentKey (246)"
            }
            Self::RegisterId => {
                "world-scoped register identifier; never bridges across worlds (244) or sealer keys (246)"
            }
        }
    }

    const fn crosses_tenant_with_receipt(self) -> bool {
        matches!(self, Self::TenantDecedent)
    }
}

pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    _env: &CliEnv,
    as_of: &str,
) -> CliResult {
    let dispatch = format_trace(
        &row.name,
        0,
        None,
        None,
        &parsed.world_id,
        regs.catalog.refusals_digest(),
    );
    match execute(row, rest, parsed, regs, as_of) {
        Ok(done) => CliResult {
            exit_code: 0,
            stdout: if parsed.json_mode {
                done.json
            } else {
                done.text
            },
            stderr: String::new(),
            trace_event: format!("{dispatch}\n{}", done.decision),
        },
        Err(refuse) => {
            let code = RefusalCode::new(refuse.code).expect("key show refusal code is valid");
            let refusal = regs
                .catalog
                .raise(
                    code,
                    RaiseContext::new(
                        refuse.detail,
                        Locator::resource("key", &row.name),
                        RefusalBasis::EpistemicRule {
                            rule: "G-KEY".to_owned(),
                        },
                    ),
                )
                .expect("key show refusal code is active");
            let mut result = build_refusal_cli_result(
                &regs.catalog,
                &row.name,
                Some(&parsed.world_id),
                as_of,
                &refusal,
                refuse.fix,
                parsed.json_mode,
                refuse.extra,
            );
            let line = decision_line(
                &row.name,
                "refused",
                &[("code", format!("FDCARE-REF-{:03}", refuse.code))],
            );
            result.trace_event = format!("{}\n{line}", result.trace_event);
            result
        }
    }
}

fn execute(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    as_of: &str,
) -> Result<Done, Box<Refuse>> {
    let raw_target = match rest {
        [one] => one.trim(),
        [] => {
            return Err(Box::new(Refuse {
                code: 346,
                detail: "missing <id>; usage: `fdcare key show <id> [--json]`".to_owned(),
                fix: Some(fdcare_cmd("key show", vec!["active".to_owned()])),
                extra: None,
            }));
        }
        _ => {
            return Err(Box::new(Refuse {
                code: 346,
                detail: "unexpected extra arguments; usage: `fdcare key show <id> [--json]`"
                    .to_owned(),
                fix: Some(fdcare_cmd("key show", vec!["active".to_owned()])),
                extra: None,
            }));
        }
    };

    if raw_target.is_empty() {
        return Err(Box::new(Refuse {
            code: 346,
            detail: "empty <id>; pass `active`, a key-space name, or a typed handle".to_owned(),
            fix: Some(fdcare_cmd("key show", vec!["active".to_owned()])),
            extra: None,
        }));
    }

    // Reject sealer-private world keys, salts, tag values, and raw hex digests with 246
    // (`KeySpaceMismatch`) without echoing the sensitive token into any output or trace field.
    if is_forbidden_secret_or_sealer_key(raw_target) {
        return Err(Box::new(Refuse {
            code: 246,
            detail: "sealer-private WorldDecedentKey, salts, and raw tag values never leave the sealer boundary (INV-ID-2, §9.5); inspect public key-space metadata instead".to_owned(),
            fix: Some(fdcare_cmd("key show", vec!["TenantDecedentKey".to_owned()])),
            extra: Some(("forbidden_key_space", JsonValue::Str("WorldSealer".to_owned()))),
        }));
    }

    if raw_target.len() > MAX_KEY_TARGET_LEN
        || !raw_target.is_ascii()
        || raw_target.bytes().any(|b| b.is_ascii_control())
    {
        return Err(Box::new(Refuse {
            code: 346,
            detail: format!(
                "invalid <id>: must be printable ASCII of at most {MAX_KEY_TARGET_LEN} bytes"
            ),
            fix: Some(fdcare_cmd("key show", vec!["active".to_owned()])),
            extra: None,
        }));
    }

    let reg_digest = Digest32::blake3(regs.verbs.digest().as_bytes());
    let query_digest = Digest32::blake3(raw_target.as_bytes()).to_hex();

    if raw_target.eq_ignore_ascii_case("active") {
        let spaces = [
            ClassifiedSpace::TenantDecedent,
            ClassifiedSpace::TenantParty,
            ClassifiedSpace::AtlasOpaque,
            ClassifiedSpace::RegisterId,
        ];
        let mut space_items = Vec::with_capacity(spaces.len());
        let mut text = String::from("key show active (M0 key spaces; zero private material):\n");
        for space in spaces {
            space_items.push(key_space_json(space));
            let _ = writeln!(
                text,
                "  {:18} [{}] {}",
                space.name(),
                space.label(),
                space.bridge_policy()
            );
        }
        let _ = writeln!(
            text,
            "  WorldDecedentKey   [sealer-private] never leaves fdcare-sealer (refuses 246)"
        );

        let mut key_obj = JsonObject::new();
        key_obj.insert("mode", JsonValue::Str("active".to_owned()));
        key_obj.insert("key_spaces", JsonValue::Array(space_items));
        key_obj.insert(
            "sealer_boundary",
            JsonValue::Str(
                "WorldDecedentKey, salts, and raw tag digests are never emitted (246)".to_owned(),
            ),
        );
        key_obj.insert("registered_bridges", JsonValue::Array(Vec::new()));
        key_obj.insert(
            "registered_bridge_count",
            JsonValue::Str("0".to_owned()),
        );

        let mut builder = ok_envelope(row, parsed, as_of, reg_digest);
        builder = builder.data_extension("key", JsonValue::Object(key_obj));
        let json = seal(builder)?;
        let decision = decision_line(
            &row.name,
            "ok",
            &[
                ("mode", "active".to_owned()),
                ("query_digest", query_digest),
            ],
        );
        return Ok(Done {
            json,
            text,
            decision,
        });
    }

    let Some(space) = classify_handle_or_space(raw_target) else {
        let near = KNOWN_QUERY_CANDIDATES
            .iter()
            .copied()
            .min_by_key(|c| damerau_levenshtein(raw_target, c))
            .unwrap_or("active");
        return Err(Box::new(Refuse {
            code: 346,
            detail: format!("unknown key handle or key space '{raw_target}'; nearest: {near}"),
            fix: Some(fdcare_cmd("key show", vec![near.to_owned()])),
            extra: Some(("nearest", JsonValue::Str(near.to_owned()))),
        }));
    };

    let mut key_obj = JsonObject::new();
    key_obj.insert("key_space", JsonValue::Str(space.name().to_owned()));
    key_obj.insert("handle", JsonValue::Str(raw_target.to_owned()));
    key_obj.insert("label", JsonValue::Str(space.label().to_owned()));
    key_obj.insert(
        "bridge_policy",
        JsonValue::Str(space.bridge_policy().to_owned()),
    );
    key_obj.insert(
        "crosses_tenant_with_receipt",
        JsonValue::Bool(space.crosses_tenant_with_receipt()),
    );
    key_obj.insert("registered_bridges", JsonValue::Array(Vec::new()));
    key_obj.insert(
        "registered_bridge_count",
        JsonValue::Str("0".to_owned()),
    );

    let text = format!(
        "key show {raw_target}\n  key_space: {}\n  label: {}\n  bridge_policy: {}\n  registered_bridges: 0\n",
        space.name(),
        space.label(),
        space.bridge_policy()
    );

    let mut builder = ok_envelope(row, parsed, as_of, reg_digest);
    builder = builder.data_extension("key", JsonValue::Object(key_obj));
    let json = seal(builder)?;
    let decision = decision_line(
        &row.name,
        "ok",
        &[
            ("key_space", space.name().to_owned()),
            ("query_digest", query_digest),
        ],
    );
    Ok(Done {
        json,
        text,
        decision,
    })
}

const MAX_KEY_TARGET_LEN: usize = 128;

fn is_forbidden_secret_or_sealer_key(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    if lower == "wdk"
        || lower.starts_with("wdk-")
        || lower.starts_with("wdk_")
        || lower.starts_with("wdk:")
        || lower.starts_with("tag-")
        || lower.starts_with("tag_")
        || lower.starts_with("tag:")
        || lower.starts_with("salt")
        || lower.contains("worlddecedent")
        || lower.contains("world_decedent")
        || lower.contains("world-decedent")
        || lower == "worldsealer"
        || lower == "world_sealer"
        || lower == "world-sealer"
        || lower.contains("private")
        || lower.contains("secret")
    {
        return true;
    }
    // Any 32-, 64-, or 128-character pure hex string may be a raw salt, tag digest, or key dump.
    matches!(raw.len(), 32 | 64 | 128) && raw.bytes().all(|b| b.is_ascii_hexdigit())
}

fn has_nonempty_suffix(raw: &str, prefixes: &[&str]) -> bool {
    prefixes
        .iter()
        .any(|p| raw.strip_prefix(p).is_some_and(|rest| !rest.is_empty()))
}

fn classify_handle_or_space(raw: &str) -> Option<ClassifiedSpace> {
    match raw {
        "TenantDecedentKey" => return Some(ClassifiedSpace::TenantDecedent),
        "TenantPartyKey" => return Some(ClassifiedSpace::TenantParty),
        "AtlasOpaque" => return Some(ClassifiedSpace::AtlasOpaque),
        "RegisterId" => return Some(ClassifiedSpace::RegisterId),
        _ => {}
    }
    if !raw
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return None;
    }
    if has_nonempty_suffix(raw, &["TDK-"]) {
        Some(ClassifiedSpace::TenantDecedent)
    } else if has_nonempty_suffix(raw, &["TPK-"]) {
        Some(ClassifiedSpace::TenantParty)
    } else if has_nonempty_suffix(raw, &["S-", "SITE-", "ORIG-"]) {
        Some(ClassifiedSpace::AtlasOpaque)
    } else if has_nonempty_suffix(raw, &["C-", "U-", "CASE-"]) {
        Some(ClassifiedSpace::RegisterId)
    } else {
        None
    }
}

fn key_space_json(space: ClassifiedSpace) -> JsonValue {
    let mut obj = JsonObject::new();
    obj.insert("key_space", JsonValue::Str(space.name().to_owned()));
    obj.insert("label", JsonValue::Str(space.label().to_owned()));
    obj.insert(
        "bridge_policy",
        JsonValue::Str(space.bridge_policy().to_owned()),
    );
    obj.insert(
        "crosses_tenant_with_receipt",
        JsonValue::Bool(space.crosses_tenant_with_receipt()),
    );
    JsonValue::Object(obj)
}

fn ok_envelope(
    row: &VerbRow,
    parsed: &ParsedArgs,
    as_of: &str,
    digest: Digest32,
) -> EnvelopeBuilder {
    let builder = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0).anchor(make_anchor(
        "CELL-REG",
        &digest.to_hex(),
        as_of,
    ));
    let world = match parsed.bound_world.as_ref() {
        Some(bound) => Some(EnvelopeWorld {
            kind: bound.world().kind(),
            instance: bound.world().instance().as_str().to_owned(),
            tenant: None,
        }),
        None => envelope_world(&parsed.world_id),
    };
    match world {
        Some(world) => builder.world(world),
        None => builder,
    }
}

fn seal(builder: EnvelopeBuilder) -> Result<String, Box<Refuse>> {
    let envelope = builder
        .seal(DeterminismClass::Exact)
        .build()
        .map_err(|e| {
            Box::new(Refuse {
                code: e.code(),
                detail: e.to_string(),
                fix: None,
                extra: None,
            })
        })?;
    Ok(format!("{}\n", envelope.to_canonical_json()))
}

fn decision_line(verb: &str, outcome: &str, fields: &[(&str, String)]) -> String {
    let mut line = format!(
        "{{\"event\":\"key_read_decision\",\"verb\":\"{}\",\"decision\":\"{}\"",
        escape_json(verb),
        escape_json(outcome)
    );
    for (key, value) in fields {
        let _ = write!(line, ",\"{}\":\"{}\"", escape_json(key), escape_json(value));
    }
    line.push('}');
    line
}
