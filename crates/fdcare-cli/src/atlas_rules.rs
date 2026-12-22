//! `atlas rules list` (BD-228, plan §13.6 and §13.9): the filters the atlas reads apply, the
//! values each one accepts and what a match means.
//!
//! The list describes parsers that run in `atlas search`, `atlas gaps`, `atlas node show` and `data
//! gaps`; the tests drive those parsers with every value below. The read opens no atlas. A filter
//! whose rule is still an open question, such as the "major cemetery" threshold (OPEN-ATLAS-1), is
//! reported as undecided. No substitute is offered for it.

use std::fmt::Write as _;

use fdcare_cli::verbs::fdcare_cmd;

use super::{
    CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32, EnvelopeBuilder, EnvelopeStatus,
    JsonObject, JsonValue, Locator, NextAction, ParsedArgs, RaiseContext, RefusalBasis,
    RefusalCode, VerbRow, build_refusal_cli_result, discovery_actions, envelope_world, escape_json,
    format_trace, make_anchor,
};

struct Rule {
    id: &'static str,
    selects: &'static str,
    /// Command and flag.
    uses: &'static [(&'static str, &'static str)],
    accepts: &'static str,
    matches: &'static str,
    /// Value and meaning.
    values: &'static [(&'static str, &'static str)],
}

struct Undecided {
    id: &'static str,
    question: &'static str,
    open_item: &'static str,
    decided_by: &'static str,
    until_then: &'static str,
}

static RULES: [Rule; 4] = [
    Rule {
        id: "site-kind",
        selects: "Sites by the kind recorded for them.",
        uses: &[("atlas search", "--kind")],
        accepts: "one listed value, spelled exactly",
        matches: "The recorded kind equals the value. Combination is a kind of its own, so Crematory leaves out a funeral home that also cremates.",
        values: &[
            ("Cemetery", "cemetery or other burial ground"),
            ("FuneralEstablishment", "funeral home or mortuary"),
            ("Crematory", "flame cremation"),
            ("HydrolysisFacility", "alkaline hydrolysis"),
            ("NorFacility", "natural organic reduction"),
            ("CareCentre", "care centre"),
            ("TransferService", "transfer service"),
            (
                "Combination",
                "two or more of the other kinds at one site; results list them",
            ),
        ],
    },
    Rule {
        id: "jurisdiction",
        selects: "Sites or census rows by jurisdiction.",
        uses: &[
            ("atlas search", "--state"),
            ("atlas gaps", "--state"),
            ("data gaps", "--geo"),
        ],
        accepts: "one exact code such as US-TX or CA-ON, or Unknown",
        matches: "The evidenced jurisdiction equals the code. A location alone assigns no jurisdiction.",
        values: &[("Unknown", "no jurisdiction is known")],
    },
    Rule {
        id: "attribute",
        selects: "Site attributes or census rows by attribute identifier.",
        uses: &[
            ("atlas node show", "--attr"),
            ("atlas gaps", "--attr"),
            ("data gaps", "--attribute"),
        ],
        accepts: "one exact attribute identifier, as atlas gaps prints it",
        matches: "The identifier equals the value.",
        values: &[],
    },
    Rule {
        id: "access",
        selects: "Census rows by how their evidence can be reached.",
        uses: &[("atlas gaps", "--access")],
        accepts: "one listed value, or Forbidden:<policy> with the exact policy identifier",
        matches: "The row counts at least one value with that access state. The state describes a source and permits nothing.",
        values: &[
            ("BulkDownload", "published for bulk download"),
            ("PublicIndividualDocument", "public, one document at a time"),
            ("PublicOnRequest", "public after a request"),
            ("OperatorControlled", "held by the site's operator"),
            ("Licensed", "available under a licence"),
            ("RestrictedPartner", "limited to a named partner"),
            ("NotCollected", "not collected by any registered source"),
            ("UnknownAvailability", "availability not established"),
        ],
    },
];

static UNDECIDED: [Undecided; 1] = [Undecided {
    id: "major-cemetery",
    question: "Which acreage or activity makes a cemetery major?",
    open_item: "OPEN-ATLAS-1",
    decided_by: "the owner, at M2",
    until_then: "No command accepts such a filter.",
}];

fn text(value: impl ToString) -> JsonValue {
    JsonValue::Str(value.to_string())
}

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut out = JsonObject::new();
    for (key, value) in fields {
        out.insert(key, value);
    }
    JsonValue::Object(out)
}

fn pairs(keys: [&str; 2], rows: &[(&str, &str)]) -> JsonValue {
    JsonValue::Array(
        rows.iter()
            .map(|(left, right)| object([(keys[0], text(left)), (keys[1], text(right))]))
            .collect(),
    )
}

fn rules_json() -> JsonValue {
    let rules = RULES
        .iter()
        .map(|rule| {
            object([
                ("id", text(rule.id)),
                ("selects", text(rule.selects)),
                ("used_by", pairs(["command", "flag"], rule.uses)),
                ("accepts", text(rule.accepts)),
                ("matches", text(rule.matches)),
                ("values", pairs(["value", "meaning"], rule.values)),
            ])
        })
        .collect();
    let undecided = UNDECIDED
        .iter()
        .map(|rule| {
            object([
                ("id", text(rule.id)),
                ("question", text(rule.question)),
                ("open_item", text(rule.open_item)),
                ("decided_by", text(rule.decided_by)),
                ("until_then", text(rule.until_then)),
            ])
        })
        .collect();
    object([
        ("rules", JsonValue::Array(rules)),
        ("undecided", JsonValue::Array(undecided)),
    ])
}

fn rules_text() -> String {
    let mut out = format!("{} atlas filters\n", RULES.len());
    for rule in &RULES {
        let _ = writeln!(out, "\n{}  {}", rule.id, rule.selects);
        for (command, flag) in rule.uses {
            let _ = writeln!(out, "  fdcare {command} {flag} <value>");
        }
        let _ = writeln!(out, "  Accepts {}.\n  {}", rule.accepts, rule.matches);
        for (value, meaning) in rule.values {
            let _ = writeln!(out, "    {value}: {meaning}");
        }
    }
    for rule in &UNDECIDED {
        let _ = writeln!(
            out,
            "\nUndecided: {}  {}\n  {} is decided by {}. {}",
            rule.id, rule.question, rule.open_item, rule.decided_by, rule.until_then
        );
    }
    out
}

struct Problem {
    code: u16,
    detail: &'static str,
}

fn answer(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    as_of: &str,
) -> Result<(String, Digest32), Problem> {
    if !rest.is_empty() {
        return Err(Problem {
            code: 346,
            detail: "atlas rules list takes no positional arguments",
        });
    }
    let data = rules_json();
    let digest = Digest32::blake3(data.to_canonical_json().as_bytes());
    if !parsed.json_mode {
        return Ok((rules_text(), digest));
    }
    let mut builder = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .anchor(make_anchor("CELL-REG", &digest.to_hex(), as_of))
        .data_extension("atlas_rules", data);
    if let Some(world) = envelope_world(&parsed.world_id) {
        builder = builder.world(world);
    }
    let actions = [
        ("atlas search", "find sites with these filters"),
        (
            "atlas gaps",
            "count what is known, by jurisdiction and attribute",
        ),
    ]
    .map(|(verb, why)| NextAction {
        command: fdcare_cmd(verb, Vec::new()),
        why: why.to_owned(),
        requires: "none".to_owned(),
    });
    for action in discovery_actions(parsed, actions.into()) {
        builder = builder.add_next_action(action);
    }
    let envelope = builder
        .seal(DeterminismClass::Exact)
        .build()
        .map_err(|error| Problem {
            code: error.code(),
            detail: "cannot encode the atlas filter list",
        })?;
    Ok((format!("{}\n", envelope.to_canonical_json()), digest))
}

pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    _env: &CliEnv,
    as_of: &str,
) -> CliResult {
    match answer(row, rest, parsed, as_of) {
        Ok((stdout, digest)) => {
            let dispatch = format_trace(
                &row.name,
                0,
                None,
                None,
                &parsed.world_id,
                regs.verbs.digest(),
            );
            let decision = format!(
                "{{\"event\":\"atlas_rules_list\",\"verb\":\"{}\",\"rules\":{},\"undecided\":{},\"rules_digest\":\"{}\"}}",
                escape_json(&row.name),
                RULES.len(),
                UNDECIDED.len(),
                digest.to_hex(),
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
                    RefusalCode::new(problem.code).expect("atlas rule refusal codes are valid"),
                    RaiseContext::new(
                        problem.detail,
                        Locator::resource("atlas", "rules"),
                        RefusalBasis::EpistemicRule {
                            rule: "OPEN-ATLAS-1".to_owned(),
                        },
                    ),
                )
                .expect("atlas rule refusal codes are active");
            build_refusal_cli_result(
                &regs.catalog,
                &row.name,
                Some(&parsed.world_id),
                as_of,
                &refusal,
                Some(fdcare_cmd("atlas rules list", Vec::new())),
                parsed.json_mode,
                None,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatch_with_env;
    use fdcare_core::rights::AccessState;
    use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
    use std::path::Path;
    use std::sync::LazyLock;

    const WORLD: &str = "sim:W-atlas-rules";

    /// An environment with that world and no atlas.
    static ENV: LazyLock<CliEnv> = LazyLock::new(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp/atlas-rules")
            .join(std::process::id().to_string());
        std::fs::create_dir_all(&root).unwrap();
        let world = WorldDescriptor::new(
            WorldSelector::parse(WORLD).unwrap(),
            Digest32::blake3(WORLD.as_bytes()),
        )
        .unwrap();
        let file = root.join("catalog.toml");
        std::fs::write(&file, WorldCatalog::new(vec![world]).unwrap().to_toml()).unwrap();
        CliEnv::from_lookup(|key| (key == "FDCARE_WORLD_CATALOG").then(|| file.clone().into()))
    });

    /// Runs `atlas rules list` with these words after it, in that world.
    fn list(more: &[&str]) -> crate::CliResult {
        let args = [&["atlas", "rules", "list", "--world", WORLD], more].concat();
        let owned: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        dispatch_with_env(&owned, &CliRegistries::embedded(), &ENV)
    }

    /// Whether `verb flag value` gets past the selector checks. An accepted value is refused only
    /// for the atlas that is not there.
    fn accepted(verb: &str, flag: &str, value: &str) -> bool {
        let mut args: Vec<&str> = verb.split(' ').collect();
        if verb == "atlas node show" {
            args.push("S-1");
        }
        args.extend([flag, value, "--world", WORLD, "--json"]);
        let owned: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let result = dispatch_with_env(&owned, &CliRegistries::embedded(), &ENV);
        let envelope = crate::tests::verify_sealed_envelope(&result.stdout);
        let refusal = envelope
            .refusal()
            .unwrap_or_else(|| panic!("{args:?} did not refuse"));
        assert_eq!(refusal.code.as_u16(), 346, "{args:?}: {}", refusal.what);
        refusal.what.contains("set FDCARE_ATLAS_ROOT")
    }

    #[test]
    fn every_listed_value_passes_the_parsers_that_apply_it() {
        for rule in &RULES {
            for (verb, flag) in rule.uses {
                for (value, _) in rule.values {
                    assert!(accepted(verb, flag, value), "{verb} {flag} {value}");
                }
            }
        }
        for (verb, flag, value) in [
            ("atlas search", "--state", "US-TX"),
            ("data gaps", "--geo", "CA-ON"),
            ("atlas node show", "--attr", "jurisdiction"),
            ("atlas gaps", "--access", "Forbidden:R-08"),
        ] {
            assert!(accepted(verb, flag, value), "{verb} {flag} {value}");
        }
    }

    #[test]
    fn values_outside_the_list_refuse_including_the_undecided_filter() {
        for (verb, flag, value) in [
            ("atlas search", "--kind", "MajorCemetery"),
            ("atlas search", "--kind", "major-cemetery"),
            ("atlas search", "--kind", "crematory"),
            ("atlas search", "--state", "unknown"),
            ("atlas gaps", "--access", "Public"),
            ("atlas gaps", "--access", "Forbidden:"),
        ] {
            assert!(!accepted(verb, flag, value), "{verb} {flag} {value}");
        }
    }

    #[test]
    fn the_list_names_every_kind_and_every_access_state() {
        fn values(id: &str) -> Vec<&'static str> {
            let rule = RULES.iter().find(|rule| rule.id == id).unwrap();
            rule.values.iter().map(|(value, _)| *value).collect()
        }
        assert_eq!(values("site-kind"), crate::atlas_nodes::KINDS);
        // A new access state fails to compile here until the list names it.
        let listed = |state: &AccessState| match state {
            AccessState::BulkDownload
            | AccessState::PublicIndividualDocument
            | AccessState::PublicOnRequest
            | AccessState::OperatorControlled
            | AccessState::Licensed
            | AccessState::RestrictedPartner
            | AccessState::NotCollected
            | AccessState::UnknownAvailability => values("access").contains(&state.as_str()),
            AccessState::Forbidden { .. } => true,
        };
        for state in [
            AccessState::BulkDownload,
            AccessState::PublicIndividualDocument,
            AccessState::PublicOnRequest,
            AccessState::OperatorControlled,
            AccessState::Licensed,
            AccessState::RestrictedPartner,
            AccessState::NotCollected,
            AccessState::UnknownAvailability,
        ] {
            assert!(listed(&state), "{}", state.as_str());
        }
        assert_eq!(values("access").len(), 8);
    }

    #[test]
    fn listed_flags_belong_to_active_commands_and_both_modes_agree() {
        let regs = CliRegistries::embedded();
        for rule in &RULES {
            for (verb, flag) in rule.uses {
                let rows = regs.verbs.active_rows();
                let row = rows
                    .iter()
                    .find(|row| row.name == *verb)
                    .unwrap_or_else(|| panic!("{verb} is not active"));
                assert!(row.flags.iter().any(|known| known == flag), "{verb} {flag}");
            }
        }
        let json = list(&["--json"]);
        assert_eq!(json.exit_code, 0, "{}", json.stderr);
        let envelope = crate::tests::verify_sealed_envelope(&json.stdout);
        let data = envelope.data().get("atlas_rules").unwrap();
        assert_eq!(data.to_canonical_json(), rules_json().to_canonical_json());
        let plain = list(&[]);
        assert_eq!(plain.exit_code, 0, "{}", plain.stderr);
        for rule in &RULES {
            assert!(plain.stdout.contains(rule.id) && plain.stdout.contains(rule.matches));
            for (value, meaning) in rule.values {
                assert!(plain.stdout.contains(&format!("{value}: {meaning}")));
            }
        }
        assert!(plain.stdout.contains("OPEN-ATLAS-1"));
        let extra = list(&["major", "--json"]);
        assert_eq!(extra.exit_code, 2);
    }
}
