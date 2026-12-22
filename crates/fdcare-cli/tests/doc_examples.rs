//! Every command shown in the README and the CLI contract, given to the compiled `fdcare`.
//!
//! The program itself says whether it knows the verb and the flags; each command runs in an empty
//! directory without a world, so most of them then refuse for the missing world, and none may
//! refuse for its spelling. What a command answers is tested elsewhere.

#![forbid(unsafe_code)]

#[path = "doc_examples/parse.rs"]
mod parse;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_cli::envelope::{Envelope, VerifyOptions};
use fdcare_cli::verbs::VerbRegistry;
use parse::{Example, examples};

const README: &str = include_str!("../../../README.md");
const CONTRACT: &str = include_str!("../CONTRACT.md");
/// Verbs that the documents describe as not admitted yet. The program has to agree.
const PLANNED: [&str; 6] = [
    "act packet",
    "demand vintage import",
    "ledger anchor",
    "money show",
    "refclass show",
    "units map",
];

fn heads(verbs: &VerbRegistry) -> BTreeSet<&str> {
    let names = verbs.all_rows().iter().map(|row| row.name.as_str());
    names.filter_map(|name| name.split(' ').next()).collect()
}

fn empty_directory(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp/doc-examples")
        .join(format!("{}-{name}", std::process::id()));
    fs::create_dir_all(&path).unwrap();
    path.canonicalize().unwrap()
}

/// Why the program does not take this command as written, if it does not.
fn misspelled(directory: &Path, args: &[String]) -> Option<String> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
    command.env_clear().current_dir(directory).args(args);
    if !args.iter().any(|arg| arg == "--json") {
        command.arg("--json");
    }
    let output = command.output().unwrap();
    let raw = String::from_utf8(output.stdout).unwrap();
    // Help is plain text even with `--json`, and there is none for an unknown command.
    if args.iter().any(|arg| arg == "--help") {
        return (!output.status.success()).then_some(raw);
    }
    let envelope = Envelope::decode_and_verify(raw.trim(), &VerifyOptions::default())
        .unwrap_or_else(|error| panic!("{args:?}: {error}\n{raw}"));
    let what = &envelope.refusal()?.what;
    let spelling = [
        "unknown verb '",
        "unknown flag '",
        "belongs to milestone",
        "`proposed`",
    ];
    spelling
        .iter()
        .any(|reason| what.contains(reason))
        .then(|| what.clone())
}

/// Each command of a document that the program does not take, with its line.
fn problems(directory: &Path, markdown: &str, verbs: &VerbRegistry) -> Vec<String> {
    let mut asked = BTreeSet::new();
    let mut out = Vec::new();
    for Example { line, args } in examples(markdown, &heads(verbs)) {
        if !asked.insert(args.clone()) {
            continue;
        }
        let shown = args.join(" ");
        // `fdcare atlas` names a group of commands.
        let group = format!("{shown} ");
        if verbs
            .active_verb_names()
            .iter()
            .any(|name| name.starts_with(&group))
        {
            continue;
        }
        let planned = PLANNED
            .iter()
            .any(|verb| shown == *verb || shown.starts_with(&format!("{verb} ")));
        match misspelled(directory, &args) {
            Some(why)
                if planned
                    && (why.contains("`proposed`") || why.contains("above active milestone")) => {}
            Some(why) => out.push(format!("line {line}: `{shown}`: {why}")),
            None if planned => out.push(format!("line {line}: `{shown}` is admitted by now")),
            None => {}
        }
    }
    out
}

#[test]
fn every_documented_command_is_one_the_program_takes() {
    let verbs = VerbRegistry::embedded_m0();
    let directory = empty_directory("as-written");
    for (name, document, shown) in [
        ("README.md", README, "demand vintage list"),
        ("CONTRACT.md", CONTRACT, "case board"),
    ] {
        let all = examples(document, &heads(verbs));
        assert!(all.len() > 50, "{name}: {} commands found", all.len());
        assert!(
            all.iter()
                .any(|example| example.args.join(" ").starts_with(shown)),
            "{name} shows `{shown}`"
        );
        assert_eq!(
            problems(&directory, document, verbs),
            Vec::<String>::new(),
            "{name}"
        );
    }
}

#[test]
fn a_misspelled_copy_is_caught() {
    let verbs = VerbRegistry::embedded_m0();
    let directory = empty_directory("misspelled");
    for (right, wrong, reason) in [
        (
            "fdcare demand vintage list",
            "fdcare demand vintages",
            "unknown verb",
        ),
        (
            "fdcare demand lanes --source",
            "fdcare demand lanes --sorce",
            "unknown flag",
        ),
        (
            "fdcare atlas gaps --state",
            "fdcare atlas gap --state",
            "unknown verb",
        ),
    ] {
        assert!(README.contains(right), "{right}");
        // Only the lines that hold the command, since the rest of the document has its own test.
        let copy: String = README
            .lines()
            .filter(|line| line.starts_with(right))
            .map(|line| format!("```\n{}\n```\n", line.replacen(right, wrong, 1)))
            .collect();
        let found = problems(&directory, &copy, verbs);
        assert!(!found.is_empty(), "{wrong}");
        assert!(found.iter().all(|why| why.contains(reason)), "{found:?}");
    }
    // The spelling that both rights sections once had, without the program's name.
    let found = problems(&directory, "Run `demand vintages` first.\n", verbs);
    assert_eq!(found.len(), 1, "{found:?}");
    let found = problems(&directory, "`fdcare worlds list --help`\n", verbs);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("unknown verb"), "{found:?}");
}

#[test]
fn commands_are_read_from_blocks_spans_and_usage_notation() {
    let heads = BTreeSet::from(["case", "calendar", "completions", "demand"]);
    let shown = |markdown: &str| -> Vec<(usize, String)> {
        examples(markdown, &heads)
            .into_iter()
            .map(|example| (example.line, example.args.join(" ")))
            .collect()
    };
    let at = |line: usize, text: &str| (line, text.to_owned());
    assert_eq!(
        shown("# Title\n\n```bash\nfdcare case show \"$id\" \\\n    --json | jq .\nls\n```\n"),
        [at(4, "case show $id --json")]
    );
    // Without the program's name, beside a line of a configuration file and another program.
    assert_eq!(
        shown("```\ndemand lanes [--source S]\ndemand = \"a b\"\nls -l\n```\n"),
        [at(2, "demand lanes --source S")]
    );
    assert_eq!(
        shown("Run `fdcare case\nshow <case> --json`, or `demand lanes`.\n"),
        [at(1, "case show <case> --json"), at(2, "demand lanes")]
    );
    assert_eq!(
        shown("- `fdcare completions <bash|zsh> [--json]`\n"),
        [
            at(1, "completions bash --json"),
            at(1, "completions zsh --json")
        ]
    );
    assert_eq!(
        shown("`calendar show --mmwr | --site <S>`\n"),
        [at(1, "calendar show --mmwr --site <S>")]
    );
    // A single word, another program, an unclosed tick and a longer tick run are no commands.
    assert_eq!(
        shown("The `case` of `br ready`, a ` tick.\n\n``case show ` `` and `fdcare`.\n"),
        [at(3, "case show `")]
    );
}
