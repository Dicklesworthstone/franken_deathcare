//! Operator discovery from the loaded registry and the binary's actual dispatch table.

use super::*;
use fdcare_claim::envelope::{DEFAULT_PAGE_LIMIT, ListPage, MAX_ENVELOPE_BYTES, MAX_PAGE_LIMIT};
use fdcare_claim::noclaim::NO_CLAIM_FLAG_KEYS;
use fdcare_cli::verbs::MCP_MAX_DEFAULT_PROFILE_TOOLS;
use std::collections::BTreeSet;
use std::fmt::Write as _;

fn strings(values: impl IntoIterator<Item = impl ToString>) -> JsonValue {
    JsonValue::Array(
        values
            .into_iter()
            .map(|s| JsonValue::Str(s.to_string()))
            .collect(),
    )
}

fn describe(row: &VerbRow, wired: bool) -> JsonValue {
    let mut verb = JsonObject::new();
    verb.insert("name", JsonValue::Str(row.name.clone()));
    verb.insert("handler_available", JsonValue::Bool(wired));
    verb.insert("kind", JsonValue::Str(row.kind.as_str().to_owned()));
    verb.insert("input_schema", JsonValue::Str(row.input_schema.clone()));
    verb.insert("output_schema", JsonValue::Str(row.output_schema.clone()));
    verb.insert("latency", JsonValue::Str(row.latency.as_str().to_owned()));
    verb.insert("flags", strings(row.all_valid_flags()));
    verb.insert("exits", strings(&row.exits));
    verb.insert("refusals", strings(&row.refusals));
    let discovery = row.id_discovery.iter().map(|rule| {
        let mut item = JsonObject::new();
        item.insert("arg", JsonValue::Str(rule.arg.clone()));
        item.insert("command", JsonValue::Str(rule.command.clone()));
        JsonValue::Object(item)
    });
    verb.insert("id_discovery", JsonValue::Array(discovery.collect()));
    JsonValue::Object(verb)
}

// Leave room for fixed discovery fields, the bounded world ID, actions, page and certificate.
const PAGE_DATA_BYTES: usize = 24 * 1024;

fn bounded_details(value: JsonValue, identity_key: &str, identity: &str) -> (JsonValue, usize) {
    let encoded = value.to_canonical_json();
    if encoded.len() <= PAGE_DATA_BYTES {
        return (value, encoded.len());
    }
    let mut summary = JsonObject::new();
    if identity.len() <= 256 {
        summary.insert(identity_key, JsonValue::Str(identity.to_owned()));
    }
    summary.insert(
        "details_omitted",
        JsonValue::Str("record exceeds envelope budget".to_owned()),
    );
    summary.insert("detail_bytes", JsonValue::Str(encoded.len().to_string()));
    summary.insert(
        "detail_digest",
        JsonValue::Str(Digest32::blake3(encoded.as_bytes()).to_hex()),
    );
    let value = JsonValue::Object(summary);
    let size = value.to_canonical_json().len();
    (value, size)
}

fn describe_refusal(entry: &fdcare_core::refusal::ActiveRefusalEntry) -> JsonValue {
    let mut item = JsonObject::new();
    item.insert("code", JsonValue::Str(entry.id.clone()));
    item.insert("exit", JsonValue::Str(entry.exit.as_u8().to_string()));
    item.insert("fix_hint", JsonValue::Str(entry.fix_hint.clone()));
    item.insert(
        "fix_cmd",
        entry
            .live_fix_cmd
            .as_ref()
            .map_or(JsonValue::Null, |cmd| JsonValue::Str(cmd.render_display())),
    );
    JsonValue::Object(item)
}

/// The section-28.5 limits, as printed in both output modes.
fn limit_values() -> [(&'static str, usize); 5] {
    [
        ("envelope_bytes", MAX_ENVELOPE_BYTES),
        ("default_page", DEFAULT_PAGE_LIMIT as usize),
        ("max_page", MAX_PAGE_LIMIT as usize),
        ("max_wait_seconds", 30),
        ("max_default_mcp_tools", MCP_MAX_DEFAULT_PROFILE_TOOLS),
    ]
}

/// Context-only selectors (INV-SURF-7): they choose a world, session, catalog, tenant or the
/// sealer socket to probe, and never grant scope.
const CONTEXT_VARIABLES: [&str; 6] = [
    "FDCARE_WORLD",
    "FDCARE_WORLD_ID",
    "FDCARE_SESSION",
    "FDCARE_WORLD_CATALOG",
    "FDCARE_TENANT",
    "FDCARE_SEALER_SOCKET",
];

fn discovery_header(
    regs: &CliRegistries,
    milestone: &str,
    world: &str,
    allow_row: &str,
) -> JsonObject {
    let mut limits = JsonObject::new();
    for (name, value) in limit_values() {
        limits.insert(name, JsonValue::Str(value.to_string()));
    }
    let mut exits = JsonObject::new();
    for (code, meaning) in [
        ("0", "ok"),
        ("2", "usage"),
        ("3", "input or state"),
        ("4", "partial or degraded"),
        ("5", "transient I/O"),
        ("6", "stale"),
        ("7", "policy or safety"),
        ("8", "verification or allowlist"),
        ("9", "unknown effect"),
    ] {
        exits.insert(code, JsonValue::Str(meaning.to_owned()));
    }
    let mut data = JsonObject::new();
    data.insert(
        "version",
        JsonValue::Str(env!("CARGO_PKG_VERSION").to_owned()),
    );
    let mut versions = JsonObject::new();
    versions.insert(
        "fdcare",
        JsonValue::Str(env!("CARGO_PKG_VERSION").to_owned()),
    );
    versions.insert("fmt_env_1", JsonValue::Str("1.0".to_owned()));
    versions.insert(
        "fmt_env_1_reader_n_minus_1",
        JsonValue::Str("0.9".to_owned()),
    );
    versions.insert(
        "verbs_digest",
        JsonValue::Str(regs.verbs.digest().to_owned()),
    );
    versions.insert(
        "refusals_digest",
        JsonValue::Str(regs.catalog.refusals_digest().to_owned()),
    );
    let mut flags = JsonObject::new();
    for key in NO_CLAIM_FLAG_KEYS {
        flags.insert(key, JsonValue::Bool(false));
    }
    data.insert("versions", JsonValue::Object(versions));
    data.insert("milestone", JsonValue::Str(milestone.to_owned()));
    data.insert("allowlist_row", JsonValue::Str(allow_row.to_owned()));
    data.insert("world", JsonValue::Str(world.to_owned()));
    // No mandate exists before M2 (`mandate show` is an M2 row).
    data.insert("mandate", JsonValue::Null);
    data.insert("flags", JsonValue::Object(flags));
    data.insert("envelope_format", JsonValue::Str("FMT-ENV-1".to_owned()));
    data.insert("limits", JsonValue::Object(limits));
    data.insert("exit_codes", JsonValue::Object(exits));
    data.insert("context_variables", strings(CONTEXT_VARIABLES));
    data.insert("real_lane", JsonValue::Str("closed".to_owned()));
    data
}

pub(super) fn handle(
    _row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    _env: &CliEnv,
    as_of: &str,
) -> CliResult {
    let invalid = |detail: &str| {
        refuse_usage_with_cmd(
            &regs.catalog,
            "capabilities",
            &parsed.world_id,
            as_of,
            detail,
            Some(fdcare_cmd("capabilities", vec![])),
            "run fdcare capabilities --json",
            parsed.json_mode,
        )
    };
    if !rest.is_empty() {
        return invalid("capabilities takes no positional arguments");
    }
    let limit = parsed.limit.as_deref().unwrap_or("50").parse::<u32>();
    let Ok(limit) = limit else {
        return invalid("--limit must be in 1..=1000");
    };
    if !(1..=MAX_PAGE_LIMIT).contains(&limit) {
        return invalid("--limit must be in 1..=1000");
    }
    let Ok(offset) = parsed.cursor.as_deref().unwrap_or("0").parse::<usize>() else {
        return invalid("--cursor must be a nonnegative offset");
    };

    // Only rows at or below the active allowlist row's verb ceiling are listed (GATE-SCOPE-01).
    let scope = match scope_status(&regs.docs_sources.allowlist_toml) {
        Ok(s) => s,
        Err(e) => {
            return refuse_scope(
                regs,
                "capabilities",
                &parsed.world_id,
                as_of,
                &e,
                parsed.json_mode,
            );
        }
    };
    let Some(ceiling) = Milestone::parse(&scope.verb_ceiling) else {
        let e = ScopeError::ContractIncomplete(format!(
            "allowlist row {} has no valid verb_ceiling",
            scope.row_id
        ));
        return refuse_scope(
            regs,
            "capabilities",
            &parsed.world_id,
            as_of,
            &e,
            parsed.json_mode,
        );
    };
    // The cursor counts verb rows in registry order, then reachable refusals in numeric order.
    let rows: Vec<&VerbRow> = regs
        .verbs
        .active_rows()
        .into_iter()
        .filter(|row| row.milestone <= ceiling)
        .collect();
    let codes: BTreeSet<_> = rows
        .iter()
        .filter(|row| dispatch_active_verb(row).is_some())
        .flat_map(|row| row.refusals.iter().copied())
        .collect();
    let reachable: Vec<_> = codes
        .into_iter()
        .filter_map(|code| regs.catalog.get_active(code))
        .collect();
    let total = rows.len() + reachable.len();
    if offset > total {
        return invalid("--cursor is beyond the capabilities list");
    }
    let milestone = regs.verbs.active_milestone().as_str();
    let mut data = discovery_header(regs, milestone, &parsed.world_id, &scope.row_id);
    let mut text = format!(
        "fdcare {} · {milestone} · {} · allowlist {} (verb ceiling {}) · mandate none\n",
        env!("CARGO_PKG_VERSION"),
        parsed.world_id,
        scope.row_id,
        scope.verb_ceiling
    );
    let _ = writeln!(
        text,
        "limits: {}",
        limit_values()
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let _ = writeln!(
        text,
        "context (never scope): {}",
        CONTEXT_VARIABLES.join(" ")
    );
    let mut verbs = Vec::new();
    let mut refusals = Vec::new();
    let mut bytes = 0;
    for index in (offset..total).take(limit as usize) {
        let (record, line, target, size) = if index < rows.len() {
            let row = rows[index];
            let wired = dispatch_active_verb(row).is_some();
            let (value, size) = bounded_details(describe(row, wired), "name", &row.name);
            let status = if wired {
                "available"
            } else {
                "awaiting handler"
            };
            (
                value,
                format!("{} [{status}]  {}", row.name, row.summary),
                &mut verbs,
                size,
            )
        } else {
            let entry = reachable[index - rows.len()];
            let (value, size) = bounded_details(describe_refusal(entry), "code", &entry.id);
            (
                value,
                format!("{}  {}", entry.id, entry.fix_hint),
                &mut refusals,
                size,
            )
        };
        if bytes > 0 && bytes + size + 1 > PAGE_DATA_BYTES {
            break;
        }
        bytes += size + 1;
        target.push(record);
        if !parsed.json_mode {
            let _ = writeln!(text, "  {line}");
        }
    }
    let end = offset + verbs.len() + refusals.len();
    let more = end < total;
    let mut actions = Vec::new();
    if more {
        let argv = vec![
            "--cursor".into(),
            end.to_string(),
            "--limit".into(),
            limit.to_string(),
        ];
        actions.push(NextAction {
            command: fdcare_cmd("capabilities", argv),
            why: "continue capability discovery".to_owned(),
            requires: "none".to_owned(),
        });
        let _ = writeln!(text, "Continue with --cursor {end} --limit {limit}.");
    }
    actions.push(NextAction {
        command: fdcare_cmd("robot-docs", vec!["guide".into()]),
        why: "inspect usage and discovery commands".to_owned(),
        requires: "none".to_owned(),
    });
    actions.extend(super::doctor::unbound_world_actions(
        parsed,
        regs.verbs.active_milestone(),
    ));
    let stdout = if parsed.json_mode {
        data.insert("verbs", JsonValue::Array(verbs));
        data.insert("refusals", JsonValue::Array(refusals));
        let page = ListPage::new(
            limit,
            parsed.cursor.as_ref().map(|_| offset.to_string()),
            more.then(|| end.to_string()),
            more,
        )
        .expect("validated page limit");
        let env = build_ok_envelope(
            "capabilities",
            &parsed.world_id,
            as_of,
            "CELL-REG",
            regs.verbs.digest(),
            "capabilities",
            JsonValue::Object(data),
            Some(page),
            discovery_actions(parsed, actions),
        );
        format!("{}\n", env.to_canonical_json())
    } else {
        text
    };
    CliResult {
        stdout,
        exit_code: 0,
        stderr: String::new(),
        trace_event: format_trace(
            "capabilities",
            0,
            None,
            None,
            &parsed.world_id,
            regs.verbs.digest(),
        ),
    }
}
