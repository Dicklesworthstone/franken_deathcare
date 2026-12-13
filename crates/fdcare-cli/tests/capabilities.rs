//! A fresh operator can discover which registered commands this binary can execute.
use fdcare_cli::envelope::{Envelope, VerifyOptions};
use fdcare_cli::verbs::VerbRegistry;
use std::process::Command;

#[test]
fn discovery_matches_loaded_registry_and_dispatch() {
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_fdcare"))
            .env_clear()
            .args(args)
            .output()
            .unwrap()
    };
    let result = invoke(&["capabilities", "--json"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let raw = std::str::from_utf8(&result.stdout).unwrap().trim();
    let envelope = Envelope::decode_and_verify(
        raw,
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap();
    let data = envelope
        .data()
        .get("capabilities")
        .unwrap()
        .as_object()
        .unwrap();
    assert_eq!(data.get("world").unwrap().as_str(), Some("unbound"));
    let exits = data.get("exit_codes").unwrap().as_object().unwrap();
    assert!(exits.get("1").is_none());
    assert_eq!(exits.get("9").unwrap().as_str(), Some("unknown effect"));
    assert!(
        data.get("context_variables")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value.as_str() == Some("FDCARE_SESSION"))
    );
    // Count every signed page. The M0 surface already exceeds the default 50 rows.
    let mut verbs = data.get("verbs").unwrap().as_array().unwrap().to_vec();
    let rows = VerbRegistry::embedded_m0().active_rows();
    let page_codes = |data: &fdcare_cli::envelope::JsonObject| -> Vec<String> {
        data.get("refusals")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|item| {
                item.as_object()
                    .unwrap()
                    .get("code")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect()
    };
    let mut codes = page_codes(data);
    let mut current = envelope;
    let mut seen = std::collections::BTreeSet::new();
    while let Some(cursor) = current
        .page()
        .and_then(|page| page.list.as_ref())
        .and_then(|list| list.next_cursor.as_ref())
    {
        assert!(seen.insert(cursor.clone()), "repeated discovery cursor");
        let cmd = &current
            .next_actions()
            .first()
            .expect("continuation")
            .command;
        assert_eq!(cmd.program, "fdcare");
        assert_eq!(cmd.verb, "capabilities");
        assert_eq!(
            cmd.argv,
            ["--cursor", cursor.as_str(), "--limit", "50", "--json"]
        );
        let args: Vec<_> = std::iter::once(cmd.verb.as_str())
            .chain(cmd.argv.iter().map(String::as_str))
            .collect();
        let result = invoke(&args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let raw = std::str::from_utf8(&result.stdout).unwrap().trim();
        let page = Envelope::decode_and_verify(
            raw,
            &VerifyOptions {
                require_certificate: true,
                ..VerifyOptions::default()
            },
        )
        .unwrap();
        let page_data = page
            .data()
            .get("capabilities")
            .unwrap()
            .as_object()
            .unwrap();
        assert!(page.world().is_none());
        assert_eq!(page_data.get("world").unwrap().as_str(), Some("unbound"));
        verbs.extend_from_slice(page_data.get("verbs").unwrap().as_array().unwrap());
        codes.extend(page_codes(page_data));
        current = page;
    }
    let catalog = fdcare_core::refusal::RefusalCatalog::embedded_m0();
    let expected_codes: std::collections::BTreeSet<_> = rows
        .iter()
        .flat_map(|row| row.refusals.iter())
        .filter_map(|code| catalog.get_active(*code))
        .map(|entry| entry.id.clone())
        .collect();
    assert_eq!(codes, expected_codes.into_iter().collect::<Vec<_>>());
    assert_eq!(verbs.len(), rows.len());
    for (item, row) in verbs.iter().zip(rows) {
        let fields = item.as_object().unwrap();
        assert_eq!(fields.get("name").unwrap().as_str(), Some(row.name.as_str()));
        assert_eq!(fields.get("input_schema").unwrap().as_str(), Some(row.input_schema.as_str()));
        assert_eq!(fields.get("handler_available").unwrap().as_bool(), Some(true), "{}", row.name);
    }
    assert!(
        codes.iter().any(|code| code == "FDCARE-REF-346"),
        "346 is not among the reachable refusals: {codes:?}"
    );
    let bad = invoke(&["capabilities", "unexpected", "--json"]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stdout).contains("FDCARE-REF-346"));
}

#[test]
fn discovery_continuations_keep_the_bound_world_without_ambient_selection() {
    use fdcare_core::ids::Digest32;
    use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!("bound-discovery-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("catalog.toml");
    let world = "sim:W-discovery";
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(
            WorldSelector::parse(world).unwrap(),
            Digest32::blake3(b"discovery"),
        )
        .unwrap(),
    ])
    .unwrap();
    std::fs::write(&path, catalog.to_toml()).unwrap();
    let read = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_fdcare"))
            .env_clear()
            .env("FDCARE_WORLD_CATALOG", &path)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let env = Envelope::decode_and_verify(
            std::str::from_utf8(&output.stdout).unwrap().trim(),
            &VerifyOptions {
                require_certificate: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(env.world().unwrap().instance, "W-discovery");
        env
    };
    for args in [
        vec!["capabilities", "--world", world, "--limit", "2", "--json"],
        vec![
            "robot-docs",
            "refusals",
            "--world",
            world,
            "--limit",
            "2",
            "--json",
        ],
    ] {
        let first = read(&args);
        let cmd = &first.next_actions().first().unwrap().command;
        assert_eq!(cmd.verb, first.verb());
        let next: Vec<_> = std::iter::once(cmd.verb.as_str())
            .chain(cmd.argv.iter().map(String::as_str))
            .collect();
        let second = read(&next);
        assert_eq!(first.anchor().heads, second.anchor().heads);
        let page = second.page().unwrap().list.as_ref().unwrap();
        assert_eq!(page.cursor.as_deref(), Some("2"));
        assert_eq!(page.limit, 2);
    }
}

#[test]
fn oversized_record_preserves_registry_order_and_all_following_pages() {
    use fdcare_core::registry::canonical_digest_str;
    use std::fs;
    use std::path::Path;

    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!("capabilities-paging-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let pinned = fdcare_cli::verbs::PINNED_VERBS_TOML;
    let entries = VerbRegistry::embedded_m0();
    let expanded = pinned.replacen(
        "input_schema = \"fdcare.in.capabilities/1\"",
        &format!("input_schema = \"fdcare.in.{}/1\"", "x".repeat(45_000)),
        1,
    );
    assert_ne!(expanded, pinned);
    let digest = canonical_digest_str(&expanded).unwrap().to_hex();
    let expanded = expanded.replacen(entries.digest(), &digest, 1);
    fs::write(dir.join("verbs.toml"), expanded).unwrap();

    let mut cursor = "0".to_owned();
    let mut names = Vec::new();
    let mut codes = Vec::new();
    let mut saw_oversized = false;
    loop {
        let output = Command::new(env!("CARGO_BIN_EXE_fdcare"))
            .env_clear()
            .env("FDCARE_REGISTRIES_DIR", &dir)
            .args([
                "capabilities",
                "--cursor",
                &cursor,
                "--limit",
                "2",
                "--json",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let raw = std::str::from_utf8(&output.stdout).unwrap().trim();
        assert!(raw.len() <= fdcare_cli::envelope::MAX_ENVELOPE_BYTES);
        let env = Envelope::decode_and_verify(
            raw,
            &VerifyOptions {
                require_certificate: true,
                ..VerifyOptions::default()
            },
        )
        .unwrap();
        let data = env.data().get("capabilities").unwrap().as_object().unwrap();
        let verbs = data.get("verbs").unwrap().as_array().unwrap();
        let refs = data.get("refusals").unwrap().as_array().unwrap();
        assert!((1..=2).contains(&(verbs.len() + refs.len())));
        for value in verbs {
            let row = value.as_object().unwrap();
            let name = row.get("name").unwrap().as_str().unwrap();
            if name == "capabilities" {
                assert!(row.get("details_omitted").is_some());
                assert!(row.get("detail_digest").is_some());
                saw_oversized = true;
            }
            names.push(name.to_owned());
        }
        codes.extend(refs.iter().map(|v| {
            v.as_object()
                .unwrap()
                .get("code")
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        }));
        let page = env.page().unwrap().list.as_ref().unwrap();
        let Some(next) = &page.next_cursor else {
            break;
        };
        assert!(next.parse::<usize>().unwrap() > cursor.parse::<usize>().unwrap());
        assert!(page.truncated);
        cursor.clone_from(next);
    }
    assert!(saw_oversized, "oversized custom registry was not loaded");
    assert_eq!(
        names,
        entries
            .active_rows()
            .iter()
            .map(|row| &row.name)
            .cloned()
            .collect::<Vec<_>>()
    );
    assert!(!codes.is_empty());
    assert!(codes.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn operator_commands_and_future_rows_stay_inert() {
    use fdcare_core::registry::{Milestone, RowStatus};

    let registry = VerbRegistry::embedded_m0();
    let advertised = registry.active_verb_names();
    let tools = registry.render_mcp_projection_json();
    let mut checked = std::collections::BTreeSet::new();
    let later = ["support check", "data import review", "data release plan"];
    for row in registry.all_rows().iter().filter(|row| {
        (row.milestone == Milestone::M0 && row.status == RowStatus::Proposed)
            || later.contains(&row.name.as_str())
    }) {
        assert_eq!(row.status, RowStatus::Proposed);
        assert!(!advertised.contains(&row.name));
        assert!(!tools.contains(&format!("\"{}\"", row.name)));
        let result = Command::new(env!("CARGO_BIN_EXE_fdcare"))
            .env_clear()
            .args(row.name.split_whitespace())
            .arg("--json")
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(8), "{}", row.name);
        let envelope = Envelope::decode_and_verify(
            std::str::from_utf8(&result.stdout).unwrap().trim(),
            &VerifyOptions {
                require_certificate: true,
                ..VerifyOptions::default()
            },
        ).unwrap();
        assert_eq!(envelope.refusal().unwrap().code.as_u16(), 524, "{}", row.name);
        checked.insert(row.name.as_str());
    }
    for name in later.into_iter().chain(["ledger anchor", "demand vintage import"]) {
        assert!(checked.contains(name), "{name}");
    }
}

#[test]
fn rehashed_operator_rows_cannot_grant_authority() {
    use fdcare_cli::verbs::PINNED_VERBS_TOML;
    use fdcare_core::registry::canonical_digest_str;

    let digest = VerbRegistry::embedded_m0().digest();
    for name in ["ledger anchor", "demand vintage import"] {
        let start = PINNED_VERBS_TOML.find(&format!("name = \"{name}\"")).unwrap();
        let raw = &PINNED_VERBS_TOML[start..];
        let block = raw.split("[[verb]]").next().unwrap();
        for (key, value, code) in [
            ("kind", "\"read\"", 524),
            ("action_class", "\"ac.ops.read\"", 524),
            ("grant_flags", "[\"--grant\"]", 524),
            ("status", "\"active\"", 524),
            ("aliases", "[\"override import\"]", 524),
            ("mcp", "{ cluster = \"ops\", profile = \"extended\" }", 546),
            ("mcp", "{ excluded = \"operator\", cluster = \"ops\", profile = \"default\" }", 526),
            ("worlds", "[\"real\"]", 325),
        ] {
            let prefix = format!("{key} = ");
            let old = block.lines().find(|line| line.starts_with(&prefix)).unwrap();
            let mut altered = PINNED_VERBS_TOML[..start].to_owned();
            altered.push_str(&raw.replacen(old, &format!("{prefix}{value}"), 1));
            let new_digest = canonical_digest_str(&altered).unwrap().to_hex();
            assert_ne!(new_digest, digest);
            let repinned = altered.replacen(digest, &new_digest, 1);
            let err = VerbRegistry::from_toml(&repinned, None, None, Default::default()).unwrap_err();
            assert_eq!(err.refusal_code, code, "{name} {key}: {err:?}");
        }
    }
}
