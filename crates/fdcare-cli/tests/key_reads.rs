//! Real CLI integration tests for `fdcare key show <id>` (§9.5–§9.6, `G-KEY`, `BD-061`).

#![forbid(unsafe_code)]

use std::process::Command;

use fdcare_claim::envelope::{Envelope, VerifyOptions};
use fdcare_claim::noclaim::NoClaimFlags;
use fdcare_core::refusal::RefusalCatalog;

fn run_key_show(args: &[&str], expected_exit: i32) -> (String, String, Envelope) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fdcare"));
    cmd.env_clear()
        .env("SOURCE_DATE_EPOCH", "1795996800")
        .args(args)
        .arg("--json");
    let out = cmd.output().expect("spawn fdcare");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(
        out.status.code(),
        Some(expected_exit),
        "args={args:?} stdout={stdout} stderr={stderr}"
    );
    let catalog = RefusalCatalog::embedded_m0();
    let env = Envelope::decode_and_verify(
        stdout.trim(),
        &VerifyOptions {
            catalog: Some(catalog),
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("FMT-ENV-1 verify failed for {args:?}: {e}\nstdout={stdout}"));
    assert_eq!(env.flags(), NoClaimFlags::ALL_FALSE);
    (stdout, stderr, env)
}

#[test]
fn key_show_classifies_active_and_typed_handles_and_refuses_246_without_secret_echo() {
    // 1. `key show active`: lists the M0 non-sealer key spaces.
    let (_, _, active) = run_key_show(&["key", "show", "active"], 0);
    let key = active.data().get("key").unwrap().as_object().unwrap();
    assert_eq!(key.get("mode").unwrap().as_str(), Some("active"));
    let spaces = key.get("key_spaces").unwrap().as_array().unwrap();
    assert_eq!(spaces.len(), 4);

    // 2. Typed handles: TenantDecedentKey, TenantPartyKey, AtlasOpaque, RegisterId.
    for (handle, want_space, want_cross) in [
        ("TDK-SIM-000001", "TenantDecedentKey", true),
        ("TenantDecedentKey", "TenantDecedentKey", true),
        ("TPK-SIM-000001", "TenantPartyKey", false),
        ("S-10", "AtlasOpaque", false),
        ("C-1-1", "RegisterId", false),
    ] {
        let (_, _, env) = run_key_show(&["key", "show", handle], 0);
        let obj = env.data().get("key").unwrap().as_object().unwrap();
        assert_eq!(obj.get("key_space").unwrap().as_str(), Some(want_space));
        assert_eq!(obj.get("handle").unwrap().as_str(), Some(handle));
        assert_eq!(
            obj.get("crosses_tenant_with_receipt").unwrap().as_bool(),
            Some(want_cross)
        );
    }

    // 3. Sealer-private WorldDecedentKey, salts, tag values, and raw hex digests refuse 246
    //    (exit 3) and NEVER echo any secret/handle/salt/hex token in stdout or stderr.
    let raw_hex_64 = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";
    let raw_hex_32 = "a1b2c3d4e5f60718293a4b5c6d7e8f90";
    for (forbidden, must_not_appear) in [
        ("WDK-SEALER-999999", true),
        ("WDK_99", true),
        ("wdk:01", true),
        ("WorldDecedentKey", false),
        ("TAG-SECRET-42", true),
        ("tag:internal-7", true),
        ("salt-tenant-01", true),
        (raw_hex_64, true),
        (raw_hex_32, true),
    ] {
        let (stdout, stderr, env) = run_key_show(&["key", "show", forbidden], 3);
        assert_eq!(env.refusal().unwrap().code.as_u16(), 246);
        if must_not_appear {
            assert!(
                !stdout.contains(forbidden) && !stderr.contains(forbidden),
                "key show MUST NEVER echo sensitive token '{forbidden}'"
            );
        }
    }

    // 4. Empty-suffix handles, oversized/control inputs, missing arg, and unknown handle refuse 346
    //    (exit 2); Real refuses 325 (exit 7).
    for empty_suffix in ["TDK-", "TPK-", "S-", "SITE-", "ORIG-", "C-", "U-", "CASE-"] {
        let (_, _, env) = run_key_show(&["key", "show", empty_suffix], 2);
        assert_eq!(
            env.refusal().unwrap().code.as_u16(),
            346,
            "empty-suffix handle '{empty_suffix}' must refuse 346"
        );
    }
    let long_input = "A".repeat(200);
    let (long_out, long_err, long_env) = run_key_show(&["key", "show", &long_input], 2);
    assert_eq!(long_env.refusal().unwrap().code.as_u16(), 346);
    assert!(!long_out.contains(&long_input) && !long_err.contains(&long_input));

    let (_, _, ctrl_env) = run_key_show(&["key", "show", "TDK-1\n2"], 2);
    assert_eq!(ctrl_env.refusal().unwrap().code.as_u16(), 346);
    let (_, _, missing) = run_key_show(&["key", "show"], 2);
    assert_eq!(missing.refusal().unwrap().code.as_u16(), 346);

    let (_, _, unknown) = run_key_show(&["key", "show", "activ"], 2);
    assert_eq!(unknown.refusal().unwrap().code.as_u16(), 346);
    assert_eq!(
        unknown
            .refusal()
            .unwrap()
            .fix_cmd
            .as_ref()
            .map(|c| c.argv.as_slice()),
        Some(["active".to_owned()].as_slice())
    );

    let (_, _, real_ref) = run_key_show(&["key", "show", "active", "--world", "real:prod"], 7);
    assert_eq!(real_ref.refusal().unwrap().code.as_u16(), 325);
}
