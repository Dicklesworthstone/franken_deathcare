//! Offline Bun probes share the Sim sandbox and the harness's JSONL/CAS path.
//! Source bytes come from the tested xtask. Compare the packages actually
//! executed with the ones read independently before and after each run.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::Command;

use fdcare_core::ids::Digest32;

use crate::e2e::{Expect, JsonValue, PathPat, format_json, parse_json};
use crate::workspace::sha256_hex;

pub(crate) const ENGINE: (&str, &str, Option<&str>) = (
    "engine_sha256",
    "web/wasm/pkg/engine.wasm",
    Some("b00d0b2b52898a44c4739f3c398f15abac135c0e5e14d965cca1c96a89f3f00a"),
);

pub(crate) struct Replay {
    pub probe: &'static str,
    pub result: &'static str,
    pub sources: &'static [(&'static str, &'static [u8])],
    /// Output field, local path and historical identity where edition-specific.
    pub assets: &'static [(&'static str, &'static str, Option<&'static str>)],
}

impl Replay {
    fn revision(&self) -> String {
        let hashes: Vec<_> = self
            .sources
            .iter()
            .flat_map(|(_, bytes)| Digest32::blake3(bytes).to_hex().into_bytes())
            .collect();
        Digest32::blake3(&hashes).to_hex()
    }

    pub fn expect(&self) -> Expect {
        let mut e = Expect::ok()
            .with_json_path("/revision", JsonValue::str(self.revision()))
            .expect("source revision path");
        for &(key, path, hash) in self.assets {
            if let Some(value) = hash {
                e = e
                    .with_json_path(&format!("/{key}"), JsonValue::str(value))
                    .expect("asset identity path");
            }
            e = e.with_evidence(PathPat::Exact(path.into()));
        }
        e = e.with_evidence(PathPat::Exact(self.result.into()));
        for &(path, _) in self.sources {
            e = e.with_evidence(PathPat::Exact(path.into()));
        }
        e
    }

    fn inputs(&self, root: &Path) -> Option<Vec<String>> {
        for &(path, bytes) in self.sources {
            if fs::read(root.join(path)).ok()?.as_slice() != bytes {
                return None;
            }
        }
        self.assets
            .iter()
            .map(|&(_, path, pinned)| {
                let digest = sha256_hex(&fs::read(root.join(path)).ok()?);
                pinned.is_none_or(|value| value == digest).then_some(digest)
            })
            .collect()
    }

    pub fn run(&self, args: &[String], public: &Path, root: &Path) -> (i32, String, String) {
        if !args.is_empty() {
            return (2, String::new(), "Browser replays take no arguments".into());
        }
        let fail = |why: &str| (8, String::new(), why.to_owned());
        let Some(before) = self.inputs(root) else {
            return fail("The replay inputs differ from the tested edition or compiled source");
        };
        let Ok(out) = Command::new("bun")
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .current_dir(root.join("web"))
            .args(["--no-install", "--no-env-file", self.probe])
            .output()
        else {
            return fail("The offline replay requires Bun and local web dependencies");
        };
        if !out.status.success() || self.inputs(root).as_ref() != Some(&before) {
            return fail("The offline replay failed or the inputs changed during execution");
        }
        let Ok(JsonValue::Object(mut evidence)) =
            parse_json(String::from_utf8_lossy(&out.stdout).trim())
        else {
            return fail("Missing or invalid replay result");
        };
        for ((key, _, _), expected) in self.assets.iter().zip(&before) {
            if evidence.get(*key).and_then(JsonValue::as_str) != Some(expected.as_str()) {
                return fail("The executed package differs from its local input");
            }
        }
        evidence.insert("revision".into(), JsonValue::str(self.revision()));
        let json = format_json(&JsonValue::Object(evidence));
        if OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(public.join(self.result))
            .and_then(|mut f| f.write_all(json.as_bytes()))
            .is_err()
        {
            return fail("Cannot create fresh browser replay evidence");
        }
        (0, json, String::new())
    }

    #[cfg(test)]
    pub fn intact(&self, root: &Path) -> bool {
        self.inputs(root).is_some()
    }
}
