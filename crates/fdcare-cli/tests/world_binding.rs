//! BD-057: discovery, binding, and a fresh process using the selected session.
use fdcare_cli::envelope::{Envelope, VerifyOptions};
use fdcare_core::ids::Digest32;
use fdcare_world::binding::{SessionBinding, WorldCatalog, WorldDescriptor, WorldSelector};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn sandbox(label: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!(
            "world-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn write_catalog(dir: &Path, ids: &[&str], revision: &str) {
    let entries = ids
        .iter()
        .map(|id| {
            WorldDescriptor::new(
                WorldSelector::parse(id).unwrap(),
                Digest32::blake3(format!("{revision}:{id}").as_bytes()),
            )
            .unwrap()
        })
        .collect();
    fs::write(
        dir.join("worlds.toml"),
        WorldCatalog::new(entries).unwrap().to_toml(),
    )
    .unwrap();
}

fn run(dir: &Path, args: &[&str], world: Option<&str>, expect: u8) -> Envelope {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fdcare"));
    let log =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-logs/world-binding.jsonl");
    cmd.env_clear()
        .args(args)
        .arg("--json")
        .env("FDCARE_WORLD_CATALOG", dir.join("worlds.toml"))
        .env("FDCARE_SESSION", dir.join("session.toml"))
        .env("FDCARE_TRACE_LOG", log);
    if let Some(world) = world {
        cmd.env("FDCARE_WORLD", world);
    }
    let out = cmd.output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(expect.into()),
        "args {args:?}: {} {}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    Envelope::decode_and_verify(
        std::str::from_utf8(&out.stdout).unwrap().trim(),
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap()
}

#[test]
fn discover_open_resume_and_detect_changed_data_across_processes() {
    let dir = sandbox("resume");
    let ids = ["sim:W-b", "replay:anchor", "sim:W-a", "shadow:tenant"];
    write_catalog(&dir, &ids, "one");
    assert_eq!(
        run(&dir, &["world", "show"], None, 2)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        345
    );
    let page = run(&dir, &["world", "list", "--limit", "1"], None, 0);
    assert!(page.world().is_none());
    let first = page.data().get("worlds").unwrap().as_array().unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(
        first[0].as_object().unwrap().get("id").unwrap().as_str(),
        Some("sim:W-a")
    );
    let next = page
        .page()
        .unwrap()
        .list
        .as_ref()
        .unwrap()
        .next_cursor
        .as_ref()
        .unwrap();
    let second = run(&dir, &["world", "list", "--cursor", next], None, 0);
    assert_eq!(
        second
            .data()
            .get("worlds")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(
        second
            .page()
            .unwrap()
            .list
            .as_ref()
            .unwrap()
            .next_cursor
            .is_none()
    );

    let opened = run(&dir, &["world", "open", "sim:W-a"], None, 0);
    assert_eq!(opened.world().unwrap().instance, "W-a");
    let binding_text = fs::read_to_string(dir.join("session.toml")).unwrap();
    let session = SessionBinding::from_toml(&binding_text).unwrap();
    assert_eq!(session.selector().to_string(), "sim:W-a");
    assert!(opened.world().unwrap().tenant.is_none());
    let shown = run(&dir, &["world", "show"], None, 0);
    let context = shown
        .data()
        .get("world_context")
        .unwrap()
        .as_object()
        .unwrap();
    assert_eq!(context.get("source").unwrap().as_str(), Some("session"));
    assert_eq!(
        context.get("data_hash").unwrap().as_str(),
        Some(session.data_hash().to_hex().as_str())
    );
    assert_eq!(
        run(&dir, &["world", "show"], Some("sim:W-b"), 0)
            .world()
            .unwrap()
            .instance,
        "W-b"
    );
    assert_eq!(
        run(
            &dir,
            &["world", "show", "--world=sim:W-a"],
            Some("sim:W-b"),
            0
        )
        .world()
        .unwrap()
        .instance,
        "W-a"
    );
    write_catalog(&dir, &ids, "two");
    assert_eq!(
        run(&dir, &["world", "show"], None, 7)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        308
    );
    run(&dir, &["world", "list"], None, 0);
    run(&dir, &["world", "open", "sim:W-a"], None, 0);
    let refreshed = run(&dir, &["world", "show"], None, 0);
    assert_ne!(refreshed.data(), shown.data());
}

#[test]
fn refused_opens_preserve_session_and_explicit_context_never_falls_back() {
    let dir = sandbox("refusal");
    write_catalog(&dir, &["sim:W-a", "sim:W-b", "replay:anchor"], "one");
    run(&dir, &["world", "open", "sim:W-a"], None, 0);
    let session = fs::read(dir.join("session.toml")).unwrap();
    for (args, world, code, exit) in [
        (vec!["world", "open", "sim:W-missing"], None, 346, 2),
        (vec!["world", "open", "replay:anchor"], None, 524, 8),
        (vec!["world", "open", "real:tenant"], None, 325, 7),
        (
            vec!["world", "open", "sim:W-a", "--world", "sim:W-b"],
            None,
            308,
            7,
        ),
        (vec!["world", "show"], Some("real:tenant"), 308, 7),
        (vec!["world", "show"], Some(""), 346, 2),
        (vec!["world", "show", "--world="], Some("sim:W-a"), 346, 2),
    ] {
        assert_eq!(
            run(&dir, &args, world, exit)
                .refusal()
                .unwrap()
                .code
                .as_u16(),
            code
        );
        assert_eq!(fs::read(dir.join("session.toml")).unwrap(), session);
    }
    fs::write(dir.join("session.toml"), "unrelated file").unwrap();
    assert_eq!(
        run(&dir, &["world", "open", "sim:W-b"], None, 2)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        346
    );
    assert_eq!(
        fs::read(dir.join("session.toml")).unwrap(),
        b"unrelated file"
    );
    assert_eq!(
        run(&dir, &["world", "show", "--world", "sim:W-b"], None, 0)
            .world()
            .unwrap()
            .instance,
        "W-b"
    );
}

#[test]
fn repeated_world_selectors_cannot_redirect_a_read_or_replace_a_session() {
    let dir = sandbox("repeated-world");
    write_catalog(&dir, &["sim:W-a", "sim:W-b"], "one");
    let session = dir.join("session.toml");
    run(&dir, &["world", "open", "sim:W-a"], None, 0);
    let before = fs::read(&session).unwrap();
    for (first, second, code, exit) in [
        ("sim:W-a", "sim:W-b", 346, 2),
        ("sim:W-b", "sim:W-b", 346, 2),
        ("shadow:tenant", "sim:W-b", 346, 2),
        ("real:tenant", "sim:W-b", 325, 7),
        ("sim:W-b", "real:tenant", 325, 7),
        ("prod-deploy", "sim:W-b", 325, 7),
        ("sim:W-b", "PROD:tenant", 325, 7),
    ] {
        let attached = format!("--world={first}");
        for verb in [&["world", "show"][..], &["world", "open", "sim:W-b"][..]] {
            let mut args = vec![attached.as_str()];
            args.extend_from_slice(verb);
            args.extend(["--world", second]);
            let response = run(&dir, &args, Some("sim:W-b"), exit);
            assert!(response.world().is_none());
            let refusal = response.refusal().unwrap();
            assert_eq!(refusal.code.as_u16(), code);
            let fix = refusal.fix_cmd.as_ref().unwrap();
            assert_eq!(fix.verb, "world list");
            if code == 346 {
                assert_eq!(fix.argv, ["--help"]);
            }
            assert_eq!(fs::read(&session).unwrap(), before);
        }
    }
    // A single explicit selector still overrides a stale or closed default.
    let opened = run(
        &dir,
        &["world", "open", "sim:W-b", "--world=sim:W-b"],
        Some("real:unused"),
        0,
    );
    assert_eq!(opened.world().unwrap().instance, "W-b");
    let resumed = run(&dir, &["world", "show"], None, 0);
    assert_eq!(resumed.world(), opened.world());
}

#[test]
fn admission_recovery_runs_under_the_same_environment_without_switching_worlds() {
    let dir = sandbox("admission-recovery");
    let session = dir.join("session.toml");
    write_catalog(&dir, &["sim:W-a", "replay:anchor", "shadow:tenant"], "one");
    // A session from a later milestone must not prevent M0 discovery.
    let saved = format!(
        "schema = \"fdcare.world_session/1\"\nworld = \"replay:anchor\"\ndata_hash = \"{}\"\n",
        Digest32::blake3(b"one:replay:anchor")
    );
    fs::write(&session, &saved).unwrap();
    let verify = VerifyOptions {
        require_certificate: true,
        ..VerifyOptions::default()
    };
    let show = &["world", "show"][..];
    let open = &["world", "open", "shadow:tenant"][..];
    for (args, world, fallback, flag) in [
        (show, None, None, "--json"),
        (open, Some("sim:W-a"), Some("real:unused"), "--json"),
        (open, Some("sim:missing"), None, "--help"),
        (show, Some("shadow:tenant"), Some("sim:W-a"), "--help"),
        (show, None, Some("replay:anchor"), "--help"),
    ] {
        let process = || {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_fdcare"));
            cmd.env_clear()
                .env("FDCARE_WORLD_CATALOG", dir.join("worlds.toml"))
                .env("FDCARE_SESSION", &session)
                .env("FDCARE_TRACE_LOG", dir.join("discovery.jsonl"));
            if let Some(value) = world {
                cmd.env("FDCARE_WORLD", value);
            }
            if let Some(value) = fallback {
                cmd.env("FDCARE_WORLD_ID", value);
            }
            cmd
        };
        let rejected = process().args(args).arg("--json").output().unwrap();
        assert_eq!(rejected.status.code(), Some(8));
        let response = Envelope::decode_and_verify(
            std::str::from_utf8(&rejected.stdout).unwrap().trim(),
            &verify,
        )
        .unwrap();
        assert!(response.world().is_none());
        let refusal = response.refusal().unwrap();
        assert_eq!(refusal.code.as_u16(), 524);
        let fix = refusal.fix_cmd.as_ref().unwrap();
        assert_eq!(fix.program, "fdcare");
        assert_eq!(fix.verb, "world list");
        assert_eq!(fix.argv, [flag]);
        let [action] = response.next_actions() else {
            panic!("expected one discovery command")
        };
        assert_eq!(&action.command, fix);
        assert!(String::from_utf8_lossy(&rejected.stderr).contains(&fix.render_display()));
        assert_eq!(fs::read_to_string(&session).unwrap(), saved);

        let result = process()
            .args(fix.verb.split_whitespace())
            .args(&fix.argv)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(0));
        let stdout = std::str::from_utf8(&result.stdout).unwrap();
        if flag == "--help" {
            assert!(stdout.starts_with("fdcare world list "));
        } else {
            let list = Envelope::decode_and_verify(stdout.trim(), &verify).unwrap();
            let [only] = list.data().get("worlds").unwrap().as_array().unwrap() else {
                panic!("expected only the admitted Sim world")
            };
            assert_eq!(
                only.as_object().unwrap().get("id").unwrap().as_str(),
                Some("sim:W-a")
            );
        }
        assert_eq!(fs::read_to_string(&session).unwrap(), saved);
    }
}

#[test]
fn max_page_of_long_ids_respects_envelope_limit_and_continues_without_loss() {
    let dir = sandbox("bounded");
    let ids = (0..200)
        .map(|n| format!("sim:W-{n:03}-{}", "x".repeat(190)))
        .collect::<Vec<_>>();
    write_catalog(
        &dir,
        &ids.iter().map(String::as_str).collect::<Vec<_>>(),
        "one",
    );
    let mut cursor = "0".to_owned();
    let mut observed = Vec::new();
    loop {
        let page = run(
            &dir,
            &["world", "list", "--limit", "1000", "--cursor", &cursor],
            None,
            0,
        );
        let entries = page.data().get("worlds").unwrap().as_array().unwrap();
        assert!(!entries.is_empty());
        observed.extend(entries.iter().map(|entry| {
            entry
                .as_object()
                .unwrap()
                .get("id")
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        }));
        let Some(next) = page
            .page()
            .unwrap()
            .list
            .as_ref()
            .unwrap()
            .next_cursor
            .as_ref()
        else {
            break;
        };
        assert_ne!(next, &cursor);
        cursor.clone_from(next);
    }
    assert_eq!(observed, ids);
}

#[test]
fn explicit_world_show_stdout_matches_frozen_envelope() {
    let dir = sandbox("golden");
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(
            WorldSelector::parse("sim:W-001").unwrap(),
            Digest32::from_hex(&"42".repeat(32)).unwrap(),
        )
        .unwrap(),
    ])
    .unwrap();
    let path = dir.join("worlds.toml");
    fs::write(&path, catalog.to_toml()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .env("FDCARE_WORLD_CATALOG", path)
        .env("SOURCE_DATE_EPOCH", "1795996800")
        .args(["world", "show", "--world", "sim:W-001", "--json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout.as_slice(),
        include_bytes!("goldens/envelopes/world_show.golden.json")
    );
}
