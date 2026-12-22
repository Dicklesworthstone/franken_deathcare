//! Verify the compiled CLI's machine-readable documentation against the
//! checkout used for parity. Text goldens cannot attest to JSON pagination.

use super::{ParsedVerbRow, run_fdcare};
use fdcare_claim::envelope::{
    Envelope, EnvelopeStatus, EnvelopeVersion, JsonObject, JsonValue, MAX_ENVELOPE_BYTES,
    VerifyOptions,
};
use fdcare_core::refusal::{CommandTemplate, RefusalCatalog};
use std::collections::BTreeSet;
use std::path::Path;

fn field<'a>(obj: &'a JsonObject, key: &str) -> Result<&'a str, String> {
    obj.get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("missing string {key}"))
}

fn array<'a>(obj: &'a JsonObject, key: &str) -> Result<&'a [JsonValue], String> {
    obj.get(key)
        .and_then(JsonValue::as_array)
        .ok_or_else(|| format!("missing array {key}"))
}

fn body(env: &Envelope) -> Result<&JsonObject, String> {
    env.data()
        .get("robot_docs")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| "missing data.robot_docs".into())
}

fn decode(raw: &str, topic: &str, opts: &VerifyOptions<'_>) -> Result<Envelope, String> {
    let raw = raw.strip_suffix('\n').unwrap_or(raw);
    if raw.len() > MAX_ENVELOPE_BYTES {
        return Err("oversized robot-docs page".into());
    }
    let env = Envelope::decode_and_verify(raw, opts).map_err(|e| e.to_string())?;
    let doc = body(&env)?;
    if env.source_version() != EnvelopeVersion::V1_0
        || env.verb() != "robot-docs"
        || env.status() != EnvelopeStatus::Ok
        || env.exit() != 0
        || env.world().is_some()
        || env.next_actions().is_empty()
        || field(doc, "topic")? != topic
        || field(doc, "schema")? != format!("fdcare.robot_docs.{}/1", topic.replace('-', "_"))
        || env.to_canonical_json() != raw
    {
        return Err(format!(
            "expected a canonical FMT-ENV-1 success for {topic}"
        ));
    }
    for action in env.next_actions() {
        let cmd = &action.command;
        if cmd.program != "fdcare"
            || cmd.argv.iter().filter(|a| a.as_str() == "--json").count() != 1
        {
            return Err(format!("{topic} action must use fdcare in JSON mode"));
        }
    }
    Ok(env)
}

fn check_schema(doc: &JsonObject, digest: &str, active: &[&ParsedVerbRow]) -> Result<(), String> {
    let rows = array(doc, "active_verbs")?;
    if field(doc, "target_kind")? != "index"
        || field(doc, "verbs_digest")? != digest
        || rows.len() != active.len()
    {
        return Err("schema index does not cover the current verb registry".into());
    }
    for (value, expected) in rows.iter().zip(active) {
        let row = value.as_object().ok_or("invalid schema row")?;
        if field(row, "name")? != expected.name
            || field(row, "kind")? != expected.kind
            || field(row, "input_schema")? != expected.input_schema
            || field(row, "output_schema")? != expected.output_schema
        {
            return Err(format!("schema index mismatch at {}", expected.name));
        }
    }
    Ok(())
}

fn check_refusals(
    env: &Envelope,
    catalog: &RefusalCatalog,
    offset: usize,
    limit: usize,
) -> Result<usize, String> {
    let doc = body(env)?;
    let active = catalog.active_entries();
    let retired = catalog.tombstoned_entries();
    let page = env
        .page()
        .and_then(|p| p.list.as_ref())
        .ok_or("missing refusal page")?;
    let items = array(doc, "items")?;
    let tombstones = array(doc, "tombstones")?;
    let end = offset.saturating_add(limit).min(active.len());
    let next = (end < active.len()).then(|| end.to_string());
    if limit == 0
        || offset >= end
        || page.limit as usize != limit
        || page.cursor.as_deref() != Some(offset.to_string().as_str())
        || page.next_cursor != next
        || page.truncated != next.is_some()
        || items.len() != end - offset
        || tombstones.len() != retired.len()
        || field(doc, "page_offset")? != offset.to_string()
        || field(doc, "page_count")? != items.len().to_string()
        || field(doc, "active_count")? != active.len().to_string()
        || field(doc, "tombstoned_count")? != retired.len().to_string()
        || field(doc, "refusals_digest")? != catalog.refusals_digest()
        || field(doc, "families_digest")? != catalog.families_digest()
    {
        return Err(format!(
            "inconsistent refusal catalog or page at offset {offset}"
        ));
    }
    for (value, entry) in items.iter().zip(active.values().skip(offset)) {
        let row = value.as_object().ok_or("invalid refusal row")?;
        let text = |cmd: &CommandTemplate| JsonValue::Str(cmd.render_display());
        let fix = entry.live_fix_cmd.as_ref().map(text);
        let planned = match fix {
            Some(_) => None,
            None => entry.planned_fix_cmd.as_ref().map(text),
        };
        if field(row, "id")? != entry.id
            || field(row, "code")? != entry.code.as_u16().to_string()
            || field(row, "name")? != entry.name
            || field(row, "family")? != entry.family
            || field(row, "exit")? != entry.exit.as_u8().to_string()
            || field(row, "recovery")? != entry.recovery.kind_name()
            || field(row, "fix_hint")? != entry.fix_hint
            || row.get("fix_cmd") != fix.as_ref()
            || row.get("planned_fix_cmd") != planned.as_ref()
        {
            return Err(format!("refusal catalog mismatch at {}", entry.id));
        }
    }
    for (value, entry) in tombstones.iter().zip(retired.values()) {
        let row = value.as_object().ok_or("invalid tombstone")?;
        if field(row, "id")? != entry.id
            || field(row, "code")? != entry.code.as_u16().to_string()
            || field(row, "superseded_by")?
                != format!("FDCARE-REF-{:03}", entry.superseded_by.as_u16())
        {
            return Err(format!("tombstone mismatch at {}", entry.id));
        }
    }
    Ok(end)
}

// Execute only an exact read continuation. The child cannot supply a
// different executable, verb, page position or extra arguments.
fn continuation(env: &Envelope, end: usize, limit: usize) -> Result<Vec<String>, String> {
    let cmd = &env
        .next_actions()
        .first()
        .ok_or("missing refusal continuation")?
        .command;
    if cmd.program != "fdcare"
        || cmd.verb != "robot-docs"
        || cmd.argv
            != [
                "refusals",
                "--cursor",
                &end.to_string(),
                "--limit",
                &limit.to_string(),
                "--json",
            ]
    {
        return Err(format!("invalid refusal continuation at offset {end}"));
    }
    Ok(std::iter::once(cmd.verb.clone())
        .chain(cmd.argv.iter().cloned())
        .collect())
}

pub(super) fn check_topic(
    bin: &Path,
    registry: &Path,
    topic: &str,
    catalog: &RefusalCatalog,
    active: &[&ParsedVerbRow],
    names: &BTreeSet<String>,
) -> Result<(usize, usize), String> {
    let opts = VerifyOptions {
        catalog: Some(catalog),
        known_verbs: Some(names),
        require_certificate: true,
        ..Default::default()
    };
    let mut args = vec![
        "robot-docs".to_owned(),
        topic.to_owned(),
        "--json".to_owned(),
    ];
    let mut offset = 0;
    let mut pages = 0;
    let mut limit = None;
    loop {
        let argv: Vec<_> = args.iter().map(String::as_str).collect();
        let (code, stdout, _) = run_fdcare(bin, registry, &argv);
        if code != 0 {
            return Err(format!(
                "robot-docs {topic} at offset {offset} exited {code}"
            ));
        }
        let env = decode(&stdout, topic, &opts)?;
        if topic == "schema" {
            check_schema(body(&env)?, catalog.verbs_digest(), active)?;
        }
        if topic != "refusals" {
            return Ok((0, 0));
        }
        let page = env
            .page()
            .and_then(|p| p.list.as_ref())
            .ok_or("missing refusal page")?;
        let size = *limit.get_or_insert(page.limit as usize);
        // Every accepted page advances, bounded by the local catalog length.
        offset = check_refusals(&env, catalog, offset, size)?;
        pages += 1;
        if offset == catalog.active_entries().len() {
            return Ok((pages, offset));
        }
        args = continuation(&env, offset, size)?;
    }
}

#[cfg(test)]
mod tests {
    use super::super::{parse_verbs_registry, resolve_fdcare_bin};
    use super::*;
    use fdcare_claim::envelope::{EnvelopeBuilder, ListPage, NextAction};
    use fdcare_core::kernelctl::DeterminismClass;
    use fdcare_core::registry::{Milestone, row_is_compiled};

    #[test]
    fn schema_index_rejects_stale_digest_missing_row_and_substituted_schema() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let bin = resolve_fdcare_bin(root, None).unwrap();
        let (digest, rows) =
            parse_verbs_registry(include_str!("../../../registries/verbs.toml")).unwrap();
        let active: Vec<_> = rows
            .iter()
            .filter(|row| row_is_compiled(row.status, row.milestone, Milestone::M0))
            .collect();
        let (exit, raw, stderr) = run_fdcare(
            &bin,
            &root.join("registries"),
            &["robot-docs", "schema", "--json"],
        );
        assert_eq!(exit, 0, "{stderr}");
        let env = decode(
            &raw,
            "schema",
            &VerifyOptions {
                require_certificate: true,
                ..Default::default()
            },
        )
        .unwrap();
        let doc = body(&env).unwrap();
        check_schema(doc, &digest, &active).unwrap();
        assert!(check_schema(doc, &"0".repeat(64), &active).is_err());
        let mut changed = doc.clone();
        let mut verbs = array(doc, "active_verbs").unwrap().to_vec();
        let mut wrong = verbs[0].as_object().unwrap().clone();
        wrong.insert("input_schema", JsonValue::Str("fdcare.in.wrong/1".into()));
        verbs[0] = JsonValue::Object(wrong);
        changed.insert("active_verbs", JsonValue::Array(verbs));
        assert!(check_schema(&changed, &digest, &active).is_err());
        changed.insert(
            "active_verbs",
            JsonValue::Array(array(doc, "active_verbs").unwrap()[1..].to_vec()),
        );
        assert!(check_schema(&changed, &digest, &active).is_err());
    }

    #[test]
    fn live_topic_rejects_substitution_tampering_and_resealed_page_defects() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let bin = resolve_fdcare_bin(root, None).unwrap();
        let catalog = crate::refusals::load_repo_catalog(root).unwrap();
        let opts = VerifyOptions {
            catalog: Some(&catalog),
            require_certificate: true,
            ..Default::default()
        };
        let (exit, raw, stderr) = run_fdcare(
            &bin,
            &root.join("registries"),
            &["robot-docs", "refusals", "--limit", "3", "--json"],
        );
        assert_eq!(exit, 0, "{stderr}");
        let live = decode(&raw, "refusals", &opts).unwrap();
        assert_eq!(check_refusals(&live, &catalog, 0, 3).unwrap(), 3);
        assert!(continuation(&live, 3, 3).is_ok());
        assert!(check_refusals(&live, &catalog, 3, 3).is_err());
        assert!(decode(&raw, "guide", &opts).is_err());
        let digest = &live.certificate().unwrap().digest;
        let tampered = raw.replacen(digest, &"0".repeat(64), 1);
        assert_ne!(tampered, raw);
        for bad in ["[]", "null", "{}", &tampered] {
            assert!(decode(bad, "refusals", &opts).is_err());
        }

        // A valid digest alone cannot establish coverage of the local catalog.
        let doc = body(&live).unwrap();
        let page = live.page().unwrap().list.as_ref().unwrap();
        let action = live.next_actions().first().unwrap();
        let reseal = |doc: &JsonObject, page: &ListPage, action: &NextAction| {
            let env = EnvelopeBuilder::new("robot-docs", EnvelopeStatus::Ok, 0)
                .anchor(live.anchor().clone())
                .data_extension("robot_docs", JsonValue::Object(doc.clone()))
                .list_page(page.clone())
                .add_next_action(action.clone())
                .seal(DeterminismClass::Exact)
                .build()
                .unwrap();
            env.to_canonical_json()
        };
        let mut text_only = action.clone();
        text_only.command.argv.retain(|arg| arg != "--json");
        assert!(decode(&reseal(doc, page, &text_only), "refusals", &opts).is_err());
        let verified = |doc: &JsonObject, page: &ListPage, action: &NextAction| {
            decode(&reseal(doc, page, action), "refusals", &opts).unwrap()
        };
        let valid = verified(doc, page, action);
        assert_eq!(check_refusals(&valid, &catalog, 0, 3).unwrap(), 3);
        let mut duplicate = array(doc, "items").unwrap().to_vec();
        duplicate[1] = duplicate[0].clone();
        // A command that is not active yet must not pass as a fix to run now.
        let mut runnable = array(doc, "items").unwrap().to_vec();
        let mut row = runnable[2].as_object().unwrap().clone();
        let planned = row.get("planned_fix_cmd").unwrap().clone();
        row.insert("fix_cmd", planned);
        runnable[2] = JsonValue::Object(row);
        for (key, value) in [
            ("items", JsonValue::Array(runnable)),
            ("items", JsonValue::Array(duplicate)),
            ("refusals_digest", JsonValue::Str("0".repeat(64))),
            ("families_digest", JsonValue::Str("0".repeat(64))),
            ("page_count", JsonValue::Str("2".into())),
            ("tombstones", JsonValue::Array(Vec::new())),
        ] {
            let mut changed = doc.clone();
            changed.insert(key, value);
            assert!(
                check_refusals(&verified(&changed, page, action), &catalog, 0, 3).is_err(),
                "{key}"
            );
        }
        let mut truncated = page.clone();
        truncated.next_cursor = None;
        truncated.truncated = false;
        assert!(check_refusals(&verified(doc, &truncated, action), &catalog, 0, 3).is_err());
        for replacement in ["0", "4"] {
            let mut wrong = action.clone();
            wrong.command.argv[2] = replacement.into();
            assert!(continuation(&verified(doc, page, &wrong), 3, 3).is_err());
        }
        let mut other = action.clone();
        other.command.verb = "why".into();
        assert!(continuation(&verified(doc, page, &other), 3, 3).is_err());
    }
}
