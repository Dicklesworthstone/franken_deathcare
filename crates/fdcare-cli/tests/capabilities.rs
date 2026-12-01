//! A fresh operator can discover which registered commands this binary can execute.
use fdcare_cli::envelope::{Envelope, VerifyOptions};
use fdcare_cli::verbs::VerbRegistry;
use std::process::Command;

#[test]
fn discovery_matches_loaded_registry_and_dispatch() {
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_fdcare"))
            .env_remove("FDCARE_REGISTRIES_DIR")
            .env_remove("FDCARE_WORLD_ID")
            .env_remove("FDCARE_SESSION")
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
    assert!(
        data.get("refusals")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .any(|item| {
                item.as_object().unwrap().get("code").unwrap().as_str() == Some("FDCARE-REF-346")
            })
    );
    let bad = invoke(&["capabilities", "unexpected", "--json"]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stdout).contains("FDCARE-REF-346"));
}
