//! Operator discovery from the loaded registry and the binary's actual dispatch table.

use super::*;
use fdcare_claim::envelope::{DEFAULT_PAGE_LIMIT, MAX_ENVELOPE_BYTES, MAX_PAGE_LIMIT};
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

pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    _env: &CliEnv,
    as_of: &str,
) -> CliResult {
    if !rest.is_empty() {
        return refuse_usage_with_cmd(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            as_of,
            "capabilities takes no positional arguments",
            Some(fdcare_cmd("capabilities", vec![])),
            "run fdcare capabilities --json",
            parsed.json_mode,
        );
    }
    let milestone = regs.verbs.active_milestone().as_str();
    let mut text = format!("fdcare {} · {milestone}\n", env!("CARGO_PKG_VERSION"));
    let mut verbs = Vec::new();
    let mut codes = BTreeSet::new();
    for verb in regs.verbs.active_rows() {
        let wired = dispatch_active_verb(verb).is_some();
        let status = if wired {
            "available"
        } else {
            "awaiting handler"
        };
        let _ = writeln!(text, "  {} [{status}]  {}", verb.name, verb.summary);
        if wired {
            codes.extend(verb.refusals.iter().copied());
        }
        verbs.push(describe(verb, wired));
    }
    let stdout = if parsed.json_mode {
        let mut limits = JsonObject::new();
        for (name, value) in [
            ("envelope_bytes", MAX_ENVELOPE_BYTES),
            ("default_page", DEFAULT_PAGE_LIMIT as usize),
            ("max_page", MAX_PAGE_LIMIT as usize),
            ("max_wait_seconds", 30),
            ("max_default_mcp_tools", MCP_MAX_DEFAULT_PROFILE_TOOLS),
        ] {
            limits.insert(name, JsonValue::Str(value.to_string()));
        }
        let refusals = codes.into_iter().filter_map(|code| {
            let entry = regs.catalog.get_active(code)?;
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
            Some(JsonValue::Object(item))
        });
        let mut data = JsonObject::new();
        data.insert(
            "version",
            JsonValue::Str(env!("CARGO_PKG_VERSION").to_owned()),
        );
        data.insert("milestone", JsonValue::Str(milestone.to_owned()));
        data.insert("envelope_format", JsonValue::Str("FMT-ENV-1".to_owned()));
        data.insert("limits", JsonValue::Object(limits));
        data.insert("verbs", JsonValue::Array(verbs));
        data.insert("refusals", JsonValue::Array(refusals.collect()));
        data.insert("real_lane", JsonValue::Str("closed".to_owned()));
        let envelope = build_ok_envelope(
            &row.name,
            &parsed.world_id,
            as_of,
            "CELL-REG",
            regs.verbs.digest(),
            "capabilities",
            JsonValue::Object(data),
            None,
            vec![NextAction {
                command: fdcare_cmd("robot-docs", vec!["guide".to_owned()]),
                why: "inspect usage and discovery commands".to_owned(),
                requires: "none".to_owned(),
            }],
        );
        format!("{}\n", envelope.to_canonical_json())
    } else {
        text
    };
    CliResult {
        stdout,
        exit_code: 0,
        stderr: String::new(),
        trace_event: format_trace(
            &row.name,
            0,
            None,
            None,
            &parsed.world_id,
            regs.verbs.digest(),
        ),
    }
}
