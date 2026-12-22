//! `ask list --repo <repo>` (BD-060, plan §31.10 and §33.11): the upstream requests registered for
//! one sibling repository, each with its priority, the milestone it is needed by, the local
//! fallback and the evidence in this repository.
//!
//! Rows come from `registries/upstream_asks.toml`, whose digest is checked on every call. The read
//! opens no sibling repository, sends nothing and says nothing about upstream acceptance
//! (INV-UA-1). A continuation token names the registry digest, the repository and the world, so a
//! token from an older registry or another query refuses `346` instead of skipping rows.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use fdcare_claim::envelope::ListPage;
use fdcare_cli::verbs::{damerau_levenshtein, fdcare_cmd};
use fdcare_core::refusal::CommandTemplate;
use fdcare_core::registry::{Milestone, TomlValue, UpstreamAskRow, load_upstream_asks};

use super::firewall_read::{Problem, authenticate, folder, metadata, read_registry};
use super::{
    CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32, EnvelopeBuilder, EnvelopeStatus,
    JsonObject, JsonValue, Locator, NextAction, ParsedArgs, RaiseContext, RefusalBasis,
    RefusalCode, VerbRow, build_refusal_cli_result, discovery_actions, envelope_world, escape_json,
    format_trace, make_anchor,
};

const EMBEDDED_ASKS: &str = include_str!("../../../registries/upstream_asks.toml");
const SCHEMA: &str = "fdcare.upstream_asks/1";
/// The sibling repositories this command answers for (plan §31.10). Rows for other upstreams stay
/// in the registry and appear in neither list.
const REPOS: [&str; 2] = ["frankensim", "franken_accounting"];
const VALUE_FLAGS: [&str; 3] = ["--repo", "--limit", "--cursor"];
const MAX_LIMIT: u32 = 1000;
/// Row bytes per page, well inside the 32,768-byte envelope.
const PAGE_BYTES: usize = 8 * 1024;
const CURSOR_FAMILY: &str = "asks1";
const NOTE: &str = "These are requests this project would make. The registry records no sending and \
                    no upstream answer; every row names the local fallback in use meanwhile.";

fn usage(detail: &'static str) -> Problem {
    Problem { code: 346, detail }
}

fn invalid(detail: &'static str) -> Problem {
    Problem { code: 526, detail }
}

fn text(value: impl ToString) -> JsonValue {
    JsonValue::Str(value.to_string())
}

/// Authenticated rows in ID order.
struct Asks {
    rows: BTreeMap<String, UpstreamAskRow>,
    digest: Digest32,
}

impl Asks {
    fn from_text(raw: &str) -> Result<Self, Problem> {
        let (doc, digest) = authenticate(raw, SCHEMA)?;
        if doc
            .get("ask")
            .is_some_and(|value| TomlValue::as_array(value).is_none())
        {
            return Err(invalid("upstream asks must be a table array"));
        }
        let loaded = load_upstream_asks(&doc, Milestone::M0)
            .map_err(|_| invalid("the upstream ask registry has a malformed row"))?;
        let mut rows = BTreeMap::new();
        for row in loaded {
            if rows.insert(row.id.clone(), row).is_some() {
                return Err(invalid("upstream ask identities must be unique"));
            }
        }
        Ok(Self { rows, digest })
    }

    fn load(env: &CliEnv) -> Result<Self, Problem> {
        match env.get("FDCARE_REGISTRIES_DIR") {
            None => Self::from_text(EMBEDDED_ASKS),
            Some(raw) => {
                let root = folder(raw)?;
                metadata(&root, true)?;
                Self::from_text(&read_registry(&root.join("upstream_asks.toml"))?)
            }
        }
    }
}

struct Query {
    repo: &'static str,
    limit: u32,
}

impl Query {
    fn parse(rest: &[String], parsed: &ParsedArgs) -> Result<Self, Problem> {
        if !rest.is_empty() {
            return Err(usage("ask list takes no positional arguments"));
        }
        for flag in VALUE_FLAGS {
            if parsed
                .passed_flags
                .iter()
                .filter(|seen| *seen == flag)
                .count()
                > 1
            {
                return Err(usage("ask list value flags may only be supplied once"));
            }
        }
        let repo = parsed
            .read_options
            .get("--repo")
            .ok_or_else(|| usage("--repo is required: frankensim or franken_accounting"))?;
        let repo = REPOS
            .into_iter()
            .find(|known| known == repo)
            .ok_or_else(|| usage("--repo takes frankensim or franken_accounting"))?;
        let limit = parsed
            .limit
            .as_deref()
            .unwrap_or("50")
            .parse()
            .ok()
            .filter(|limit| (1..=MAX_LIMIT).contains(limit))
            .ok_or_else(|| usage("--limit must be in 1..=1000"))?;
        Ok(Self { repo, limit })
    }
}

/// The digest of everything that decides which row an offset means.
fn pin(asks: &Asks, repo: &str, world: &str) -> String {
    let mut bytes = b"fdcare:ask-list:v1\0".to_vec();
    bytes.extend_from_slice(asks.digest.as_bytes());
    for part in [repo, world] {
        bytes.extend_from_slice(&(part.len() as u64).to_le_bytes());
        bytes.extend_from_slice(part.as_bytes());
    }
    Digest32::blake3(&bytes).to_hex()
}

fn offset(cursor: Option<&str>, pin: &str) -> Result<usize, Problem> {
    let Some(raw) = cursor else { return Ok(0) };
    let mut parts = raw.splitn(3, ':');
    let (family, found, number) = (parts.next(), parts.next(), parts.next());
    if family != Some(CURSOR_FAMILY) {
        return Err(usage("invalid ask list cursor, restart without --cursor"));
    }
    if found != Some(pin) {
        return Err(usage(
            "the cursor belongs to another repository, world or registry version, restart without --cursor",
        ));
    }
    let number = number.unwrap_or_default();
    number
        .parse::<usize>()
        .ok()
        .filter(|value| value.to_string() == number)
        .ok_or_else(|| usage("invalid ask list cursor, restart without --cursor"))
}

fn describe(row: &UpstreamAskRow) -> JsonValue {
    let mut out = JsonObject::new();
    for (key, value) in [
        ("id", &row.id),
        ("priority", &row.priority),
        ("needed_by", &row.needed),
        ("what", &row.what),
        ("fallback", &row.fallback),
    ] {
        out.insert(key, text(value));
    }
    for (key, value) in [
        ("citation", &row.citation),
        ("consumed_by_bead", &row.consumed_by_bead),
    ] {
        out.insert(key, value.as_ref().map_or(JsonValue::Null, text));
    }
    out.insert(
        "anchors",
        JsonValue::Array(row.anchors.iter().map(text).collect()),
    );
    JsonValue::Object(out)
}

struct Page<'a> {
    rows: Vec<&'a UpstreamAskRow>,
    values: Vec<JsonValue>,
    total: usize,
    list: ListPage,
}

fn page<'a>(
    asks: &'a Asks,
    query: &Query,
    parsed: &ParsedArgs,
    pin: &str,
) -> Result<Page<'a>, Problem> {
    let start = offset(parsed.cursor.as_deref(), pin)?;
    let matching: Vec<_> = asks
        .rows
        .values()
        .filter(|row| row.repo == query.repo)
        .collect();
    let total = matching.len();
    if start > total {
        return Err(usage("the cursor is past the end of the ask list"));
    }
    let mut rows = Vec::new();
    let mut values = Vec::new();
    let mut bytes = 0;
    for row in matching.into_iter().skip(start).take(query.limit as usize) {
        let value = describe(row);
        let size = value.to_canonical_json().len() + 1;
        if size > PAGE_BYTES {
            return Err(invalid("an upstream ask exceeds the page size"));
        }
        if bytes + size > PAGE_BYTES {
            break;
        }
        bytes += size;
        rows.push(row);
        values.push(value);
    }
    let end = start + rows.len();
    let next = (end < total).then(|| format!("{CURSOR_FAMILY}:{pin}:{end}"));
    let more = next.is_some();
    let list = ListPage::new(query.limit, parsed.cursor.clone(), next, more)
        .map_err(|_| usage("--limit must be in 1..=1000"))?;
    Ok(Page {
        rows,
        values,
        total,
        list,
    })
}

fn list_command(repo: &str) -> CommandTemplate {
    fdcare_cmd("ask list", vec!["--repo".into(), repo.into()])
}

fn answer(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    env: &CliEnv,
    as_of: &str,
) -> Result<(String, String), Problem> {
    let query = Query::parse(rest, parsed)?;
    let asks = Asks::load(env)?;
    let pin = pin(&asks, query.repo, &parsed.world_id);
    let page = page(&asks, &query, parsed, &pin)?;
    let next = page.list.next_cursor.clone();
    let decision = format!(
        "{{\"event\":\"ask_list_decision\",\"verb\":\"{}\",\"repo\":\"{}\",\"registry_digest\":\"{}\",\"matching\":{},\"returned\":{},\"more\":{}}}",
        escape_json(&row.name),
        query.repo,
        asks.digest.to_hex(),
        page.total,
        page.rows.len(),
        next.is_some(),
    );
    if !parsed.json_mode {
        let mut out = format!("{} upstream requests for {}\n", page.total, query.repo);
        for ask in &page.rows {
            let _ = writeln!(
                out,
                "{}  {}  needed by {}\n  {}\n  fallback: {}",
                ask.id, ask.priority, ask.needed, ask.what, ask.fallback
            );
        }
        if let Some(next) = &next {
            let _ = writeln!(out, "Continue with --cursor {next}");
        }
        let _ = writeln!(out, "{NOTE}");
        return Ok((out, decision));
    }

    let mut data = JsonObject::new();
    data.insert("repo", text(query.repo));
    data.insert("registry_digest", text(asks.digest.to_hex()));
    data.insert("matching", text(page.total));
    data.insert("asks", JsonValue::Array(page.values));
    data.insert("note", text(NOTE));
    let mut actions = Vec::new();
    if let Some(next) = next {
        let mut command = list_command(query.repo);
        command.argv.extend([
            "--limit".into(),
            query.limit.to_string(),
            "--cursor".into(),
            next,
        ]);
        actions.push(NextAction {
            command,
            why: "continue this ask list".to_owned(),
            requires: "none".to_owned(),
        });
    }
    for other in REPOS.into_iter().filter(|repo| *repo != query.repo) {
        actions.push(NextAction {
            command: list_command(other),
            why: "read the other repository's requests".to_owned(),
            requires: "none".to_owned(),
        });
    }
    let mut builder = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .anchor(make_anchor("CELL-REG", &asks.digest.to_hex(), as_of))
        .data_extension("ask", JsonValue::Object(data))
        .list_page(page.list);
    if let Some(world) = envelope_world(&parsed.world_id) {
        builder = builder.world(world);
    }
    for action in discovery_actions(parsed, actions) {
        builder = builder.add_next_action(action);
    }
    let envelope = builder
        .seal(DeterminismClass::Exact)
        .build()
        .map_err(|error| Problem {
            code: error.code(),
            detail: "cannot encode the bounded ask list",
        })?;
    Ok((format!("{}\n", envelope.to_canonical_json()), decision))
}

/// The nearest admitted repository, so the suggested command runs as written.
fn suggestion(parsed: &ParsedArgs) -> CommandTemplate {
    let wanted = parsed.read_options.get("--repo").map_or("", String::as_str);
    let repo = REPOS
        .into_iter()
        .min_by_key(|repo| damerau_levenshtein(wanted, repo))
        .unwrap_or(REPOS[0]);
    list_command(repo)
}

pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    match answer(row, rest, parsed, env, as_of) {
        Ok((stdout, decision)) => {
            let dispatch = format_trace(
                &row.name,
                0,
                None,
                None,
                &parsed.world_id,
                regs.verbs.digest(),
            );
            CliResult {
                exit_code: 0,
                stdout,
                stderr: String::new(),
                trace_event: format!("{dispatch}\n{decision}"),
            }
        }
        Err(problem) => {
            let refusal = regs
                .catalog
                .raise(
                    RefusalCode::new(problem.code).expect("ask list refusal codes are valid"),
                    RaiseContext::new(
                        problem.detail,
                        Locator::resource("registry", "upstream_asks"),
                        RefusalBasis::EpistemicRule {
                            rule: "INV-UA-1".to_owned(),
                        },
                    ),
                )
                .expect("ask list refusal codes are active");
            // A registry that fails its digest is not repaired by asking again.
            let fix = if problem.code == 346 {
                suggestion(parsed)
            } else {
                fdcare_cmd("why", vec![problem.code.to_string()])
            };
            build_refusal_cli_result(
                &regs.catalog,
                &row.name,
                Some(&parsed.world_id),
                as_of,
                &refusal,
                Some(fix),
                parsed.json_mode,
                None,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursors_name_the_registry_the_repository_and_the_world() {
        let asks = Asks::from_text(EMBEDDED_ASKS).unwrap();
        let mut older = Asks::from_text(EMBEDDED_ASKS).unwrap();
        older.digest = Digest32::blake3(b"older registry");
        let good = pin(&asks, "frankensim", "sim:W1");
        assert_eq!(offset(None, &good).unwrap(), 0);
        assert_eq!(offset(Some(&format!("asks1:{good}:7")), &good).unwrap(), 7);
        for other in [
            pin(&older, "frankensim", "sim:W1"),
            pin(&asks, "franken_accounting", "sim:W1"),
            pin(&asks, "frankensim", "sim:W2"),
        ] {
            assert_ne!(other, good);
            assert_eq!(
                offset(Some(&format!("asks1:{other}:7")), &good)
                    .unwrap_err()
                    .code,
                346
            );
        }
        for malformed in [
            "7".to_owned(),
            format!("asks1:{good}"),
            format!("asks1:{good}:"),
            format!("asks1:{good}:07"),
            format!("asks1:{good}:-1"),
            format!("asks1:{good}:7:1"),
            format!("rules1:{good}:7"),
        ] {
            assert_eq!(
                offset(Some(&malformed), &good).unwrap_err().code,
                346,
                "{malformed}"
            );
        }
    }

    #[test]
    fn a_registry_with_a_wrong_digest_schema_or_repeated_id_is_refused() {
        let forged = EMBEDDED_ASKS.replacen("priority = \"P0\"", "priority = \"P3\"", 1);
        assert_ne!(forged, EMBEDDED_ASKS);
        assert_eq!(Asks::from_text(&forged).err().unwrap().code, 235);

        let restamp = |raw: &str| {
            let doc = fdcare_core::registry::parse_toml(raw).unwrap();
            let digest = fdcare_core::registry::canonical_digest(&doc).to_hex();
            let line = raw
                .lines()
                .find(|line| line.starts_with("digest = "))
                .unwrap();
            raw.replacen(line, &format!("digest = \"{digest}\""), 1)
        };
        assert_eq!(
            restamp(EMBEDDED_ASKS),
            EMBEDDED_ASKS,
            "the control stays valid"
        );
        let schema = EMBEDDED_ASKS.replacen(SCHEMA, "fdcare.upstream_asks/9", 1);
        assert_eq!(Asks::from_text(&restamp(&schema)).err().unwrap().code, 526);
        let first = EMBEDDED_ASKS.split("[[ask]]").nth(1).unwrap();
        let repeated = format!("{EMBEDDED_ASKS}\n[[ask]]{first}");
        let error = Asks::from_text(&restamp(&repeated)).err().unwrap();
        assert_eq!(
            (error.code, error.detail),
            (526, "upstream ask identities must be unique")
        );
    }
}
