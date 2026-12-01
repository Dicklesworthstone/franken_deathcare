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
    let verbs = data.get("verbs").unwrap().as_array().unwrap();
    let rows = VerbRegistry::embedded_m0().active_rows();
    assert_eq!(verbs.len(), rows.len());
    for (item, row) in verbs.iter().zip(rows) {
        let fields = item.as_object().unwrap();
        assert_eq!(
            fields.get("name").unwrap().as_str(),
            Some(row.name.as_str())
        );
        assert_eq!(
            fields.get("input_schema").unwrap().as_str(),
            Some(row.input_schema.as_str())
        );
        if row.name == "capabilities" || row.name == "why" {
            assert_eq!(
                fields.get("handler_available").unwrap().as_bool(),
                Some(true)
            );
        }
    }
    // Reachable refusals follow the verbs in numeric order, so as more verbs become active 346 can
    // move past the first page: collect the refusals of every page by following the cursor.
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
    let mut next = envelope
        .page()
        .and_then(|page| page.list.as_ref())
        .and_then(|list| list.next_cursor.clone());
    while let Some(cursor) = next {
        let result = invoke(&["capabilities", "--cursor", &cursor, "--json"]);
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
        codes.extend(page_codes(
            page.data()
                .get("capabilities")
                .unwrap()
                .as_object()
                .unwrap(),
        ));
        next = page
            .page()
            .and_then(|page| page.list.as_ref())
            .and_then(|list| list.next_cursor.clone());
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
