//! Script table definitions, argv/world/path validation, and the central e2e script registry
//! (`fdc-program-upi.1.2`, plan §41.1).
//!
//! Downstream beads register their `e2e:<name>` acceptance scripts here so `xtask e2e <name>`,
//! `xtask e2e --all`, and `xtask e2e --replay <name>` all execute through one uniform harness.

use std::fmt;
use std::path::Path;

use crate::e2e::log::{CAS_BLAKE3_PREFIX, JsonPtr, JsonValue, LogError, is_hex64};

/// Raw byte payload passed to a step's standard input.
pub type Bytes = Vec<u8>;

/// Canonical FrankenDeathcare refusal code (`FDCARE-REF-<NNN>`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RefusalCode(String);

impl RefusalCode {
    /// Construct a canonical refusal code from its numeric id (e.g. `308` -> `"FDCARE-REF-308"`).
    #[must_use]
    pub fn from_u16(code: u16) -> Self {
        Self(format!("FDCARE-REF-{code}"))
    }

    /// Parse and validate a canonical refusal code string (`"FDCARE-REF-NNN"`).
    pub fn parse(raw: &str) -> Result<Self, ScriptViolation> {
        let trimmed = raw.trim();
        let digits = trimmed
            .strip_prefix("FDCARE-REF-")
            .ok_or_else(|| ScriptViolation {
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "use canonical refusal code syntax 'FDCARE-REF-<NNN>'",
                detail: format!("invalid refusal code '{trimmed}'"),
            })?;
        if digits.is_empty()
            || digits.len() > 4
            || !digits.bytes().all(|b| b.is_ascii_digit())
            || digits.parse::<u16>().is_err()
        {
            return Err(ScriptViolation {
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "use canonical refusal code syntax 'FDCARE-REF-<NNN>'",
                detail: format!("invalid refusal code digits in '{trimmed}'"),
            });
        }
        Ok(Self(trimmed.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RefusalCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Expected evidence path or CAS digest pattern attached to a [`Step`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathPat {
    /// Exact relative path under the run's public world directory or repository root.
    Exact(String),
    /// Relative glob supporting `*` and `?` wildcards (no `..` or absolute paths).
    Glob(String),
    /// Matches any `cas:blake3:<64hex>` content-addressed payload entry recorded for the step.
    CasDigest,
}

impl PathPat {
    /// Validate that this evidence pattern is strictly relative and free of path traversal.
    pub fn validate(&self) -> Result<(), ScriptViolation> {
        match self {
            Self::Exact(p) | Self::Glob(p) => {
                if p.trim().is_empty() {
                    return Err(ScriptViolation {
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "provide a non-empty relative evidence path pattern",
                        detail: "empty evidence PathPat".to_owned(),
                    });
                }
                if p.starts_with('/') || p.starts_with('\\') || p.contains("..") {
                    return Err(ScriptViolation {
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "use a relative path without '..' under the world or repo directory",
                        detail: format!("unsafe evidence PathPat '{p}'"),
                    });
                }
                if looks_like_sealed_truth_ref(p) {
                    return Err(ScriptViolation {
                        refusal_code: "FDCARE-REF-601",
                        exit_code: 7,
                        fix: "ask the sealer for scores; e2e tests never read sealed truth directly",
                        detail: format!("evidence pattern '{p}' references sealed truth"),
                    });
                }
                Ok(())
            }
            Self::CasDigest => Ok(()),
        }
    }

    /// Check whether a candidate relative evidence path or CAS ref matches this pattern.
    #[must_use]
    pub fn matches(&self, candidate: &str) -> bool {
        match self {
            Self::Exact(p) => candidate == p,
            Self::Glob(pat) => glob_match(pat, candidate),
            Self::CasDigest => candidate
                .strip_prefix(CAS_BLAKE3_PREFIX)
                .is_some_and(is_hex64),
        }
    }

    #[must_use]
    pub fn display_str(&self) -> &str {
        match self {
            Self::Exact(p) | Self::Glob(p) => p.as_str(),
            Self::CasDigest => "cas:blake3:*",
        }
    }
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            pi += 1;
            star_ti = ti;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Declarative expectations checked on a [`Step`]'s execution result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expect {
    pub exit: i32,
    pub refusal: Option<RefusalCode>,
    pub json_paths: Vec<(JsonPtr, JsonValue)>,
    pub evidence: Vec<PathPat>,
}

impl Expect {
    /// Expect exit code `0`, no refusal, and no extra assertions.
    #[must_use]
    pub fn ok() -> Self {
        Self {
            exit: 0,
            refusal: None,
            json_paths: Vec::new(),
            evidence: Vec::new(),
        }
    }

    /// Expect a specific exit code.
    #[must_use]
    pub fn with_exit(mut self, exit: i32) -> Self {
        self.exit = exit;
        self
    }

    /// Expect a canonical refusal code (also requires non-empty `refusal_fix`).
    #[must_use]
    pub fn with_refusal(mut self, code: RefusalCode) -> Self {
        self.refusal = Some(code);
        self
    }

    /// Add a JSON Pointer assertion evaluated against the command's robot JSON output.
    pub fn with_json_path(mut self, ptr: &str, expected: JsonValue) -> Result<Self, LogError> {
        self.json_paths.push((JsonPtr::new(ptr)?, expected));
        Ok(self)
    }

    /// Require an evidence path or CAS digest pattern to exist after the step runs.
    #[must_use]
    pub fn with_evidence(mut self, pat: PathPat) -> Self {
        self.evidence.push(pat);
        self
    }
}

/// Single deterministic command step inside an e2e [`Script`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub name: String,
    pub argv: Vec<String>,
    pub stdin: Option<Bytes>,
    pub expect: Expect,
}

impl Step {
    #[must_use]
    pub fn new(name: impl Into<String>, argv: Vec<String>, expect: Expect) -> Self {
        Self {
            name: name.into(),
            argv,
            stdin: None,
            expect,
        }
    }

    #[must_use]
    pub fn with_stdin(mut self, stdin: Bytes) -> Self {
        self.stdin = Some(stdin);
        self
    }
}

/// Registered deterministic e2e script executed against a sealed Sim world `(world_id, seed)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    pub name: String,
    pub description: String,
    pub world_id: String,
    pub seed: u64,
    pub steps: Vec<Step>,
    /// Number of steps expected to record `result: "fail"` in expected-negative self-tests.
    /// Zero for all standard scripts; `1` for `e2e:harness-selftest`.
    pub expected_failed_steps: usize,
    /// Optional checked-in golden JSONL file path (relative to repo root) compared against
    /// the timing-zeroed output log.
    pub golden_log_relpath: Option<String>,
}

impl Script {
    /// Canonical `e2e:<name>` test identifier written into JSONL records.
    #[must_use]
    pub fn test_id(&self) -> String {
        format!("e2e:{}", self.name)
    }
}

/// Pre-spawn or configuration guard failure with a canonical refusal code and fix hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptViolation {
    pub refusal_code: &'static str,
    pub exit_code: i32,
    pub fix: &'static str,
    pub detail: String,
}

impl fmt::Display for ScriptViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} (exit {}): {} [fix: {}]",
            self.refusal_code, self.exit_code, self.detail, self.fix
        )
    }
}

impl std::error::Error for ScriptViolation {}

/// Structured refusal returned when `xtask e2e <name>` cannot find `<name>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownScriptError {
    pub requested: String,
    pub registered: Vec<String>,
    pub refusal_code: &'static str,
    pub exit_code: i32,
    pub fix: String,
}

impl fmt::Display for UnknownScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} (exit {}): unknown e2e script '{}'; registered scripts: [{}] [fix: {}]",
            self.refusal_code,
            self.exit_code,
            self.requested,
            self.registered.join(", "),
            self.fix
        )
    }
}

impl std::error::Error for UnknownScriptError {}

/// Shell executables forbidden as `argv[0]` (or via `env <shell>`).
const SHELL_EXECUTABLES: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "dash",
    "ksh",
    "csh",
    "tcsh",
    "fish",
    "cmd",
    "cmd.exe",
    "powershell",
    "pwsh",
];

/// Network client binaries forbidden in offline e2e scripts.
const NETWORK_BINARIES: &[&str] = &[
    "curl", "wget", "nc", "netcat", "ncat", "socat", "ssh", "scp", "sftp", "ftp", "telnet", "dig",
    "nslookup", "ping", "rsync",
];

/// Validate a script's `world_id` (synthetic Sim only; Real closed; zero PII).
pub fn validate_world_id(world_id: &str) -> Result<(), ScriptViolation> {
    let trimmed = world_id.trim();
    if trimmed.is_empty() {
        return Err(ScriptViolation {
            refusal_code: "FDCARE-REF-345",
            exit_code: 2,
            fix: "pass an explicit synthetic Sim world id such as 'sim-selftest-001'",
            detail: "world_id must not be empty".to_owned(),
        });
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower == "real"
        || lower.starts_with("real-")
        || lower.starts_with("real_")
        || lower == "prod"
        || lower.starts_with("prod-")
        || lower.contains("production")
    {
        return Err(ScriptViolation {
            refusal_code: "FDCARE-REF-325",
            exit_code: 7,
            fix: "use a synthetic Sim world id such as 'sim-selftest-001'; Real stays closed through M4",
            detail: format!("world_id '{trimmed}' targets Real deployment, which is closed"),
        });
    }
    if contains_pii_text(trimmed) {
        return Err(ScriptViolation {
            refusal_code: "FDCARE-REF-212",
            exit_code: 7,
            fix: "replace the value with a synthetic id; personal data never enter a fixture",
            detail: format!("world_id '{trimmed}' matches forbidden personal-data pattern"),
        });
    }
    if trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || !(trimmed.starts_with("sim-") || trimmed.starts_with("world-sim-"))
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(ScriptViolation {
            refusal_code: "FDCARE-REF-308",
            exit_code: 7,
            fix: "use a synthetic Sim world id with prefix 'sim-' or 'world-sim-' and ASCII [A-Za-z0-9._-]",
            detail: format!("invalid synthetic Sim world_id '{trimmed}'"),
        });
    }
    Ok(())
}

/// Validate a step's `argv` prior to process spawn:
/// - rejects empty argv, shell executables, shell-string commands (`sh -c`, whitespace/metachars)
/// - rejects network client executables and remote URLs (`FDCARE-REF-522`)
/// - rejects direct sealed-truth paths or flags (`FDCARE-REF-601`)
/// - rejects personal data (`FDCARE-REF-212`)
pub fn validate_argv(argv: &[String]) -> Result<(), ScriptViolation> {
    if argv.is_empty() {
        return Err(ScriptViolation {
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "pass a non-empty argv array of separate tokens",
            detail: "step command argv must not be empty".to_owned(),
        });
    }

    let prog = &argv[0];
    if prog.trim().is_empty()
        || prog.chars().any(char::is_whitespace)
        || prog.contains('\0')
        || contains_shell_metachar(prog)
    {
        return Err(ScriptViolation {
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "pass argv as separate tokens with a non-shell executable; shell strings are forbidden",
            detail: format!(
                "argv[0] '{prog}' looks like a shell string or contains whitespace/shell metacharacters"
            ),
        });
    }

    let prog_base = executable_basename(prog).to_ascii_lowercase();
    if SHELL_EXECUTABLES.contains(&prog_base.as_str()) {
        return Err(ScriptViolation {
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "pass argv as separate tokens with a non-shell executable; shell strings are forbidden",
            detail: format!("shell executable '{prog}' is forbidden in e2e step argv"),
        });
    }

    // Reject `env ... <shell>` smuggling.
    if prog_base == "env" {
        for arg in &argv[1..] {
            if arg.starts_with('-') || arg.contains('=') {
                continue;
            }
            let inner = executable_basename(arg).to_ascii_lowercase();
            if SHELL_EXECUTABLES.contains(&inner.as_str()) {
                return Err(ScriptViolation {
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "pass argv as separate tokens with a non-shell executable; shell strings are forbidden",
                    detail: format!(
                        "shell invocation via env ('{arg}') is forbidden in e2e step argv"
                    ),
                });
            }
            if NETWORK_BINARIES.contains(&inner.as_str()) {
                return Err(ScriptViolation {
                    refusal_code: "FDCARE-REF-522",
                    exit_code: 7,
                    fix: "remove network access; e2e harness runs offline with network denied",
                    detail: format!("network client via env ('{arg}') is denied in e2e harness"),
                });
            }
            break;
        }
    }

    if NETWORK_BINARIES.contains(&prog_base.as_str()) {
        return Err(ScriptViolation {
            refusal_code: "FDCARE-REF-522",
            exit_code: 7,
            fix: "remove network access; e2e harness runs offline with network denied",
            detail: format!("network client executable '{prog}' is denied in e2e harness"),
        });
    }

    for (idx, arg) in argv.iter().enumerate() {
        if arg.contains('\0') {
            return Err(ScriptViolation {
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "remove NUL bytes from argv tokens",
                detail: format!("argv[{idx}] contains NUL byte"),
            });
        }
        let lower = arg.to_ascii_lowercase();
        if lower.contains("http://")
            || lower.contains("https://")
            || lower.contains("ws://")
            || lower.contains("wss://")
            || lower.contains("tcp://")
            || lower.contains("udp://")
        {
            return Err(ScriptViolation {
                refusal_code: "FDCARE-REF-522",
                exit_code: 7,
                fix: "remove network access; e2e harness runs offline with network denied",
                detail: format!("argv[{idx}] ('{arg}') contains a network URL"),
            });
        }
        if looks_like_sealed_truth_ref(arg) {
            return Err(ScriptViolation {
                refusal_code: "FDCARE-REF-601",
                exit_code: 7,
                fix: "ask the sealer for scores; e2e tests never read sealed truth directly",
                detail: format!("argv[{idx}] ('{arg}') attempts direct sealed-truth access"),
            });
        }
        if contains_pii_text(arg) {
            return Err(ScriptViolation {
                refusal_code: "FDCARE-REF-212",
                exit_code: 7,
                fix: "replace the value with a synthetic id; personal data never enter a fixture",
                detail: format!("argv[{idx}] matches forbidden personal-data pattern (INV-P10)"),
            });
        }
    }

    Ok(())
}

fn executable_basename(prog: &str) -> &str {
    Path::new(prog)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(prog)
}

fn contains_shell_metachar(s: &str) -> bool {
    s.contains("&&")
        || s.contains("||")
        || s.contains("$(")
        || s.bytes()
            .any(|b| matches!(b, b';' | b'|' | b'&' | b'`' | b'>' | b'<' | b'\n' | b'\r'))
}

/// Detect arguments or paths targeting sealed truth storage rather than sealer score APIs.
#[must_use]
pub fn looks_like_sealed_truth_ref(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("sealed_truth")
        || lower.contains("truth.sealed")
        || lower.ends_with(".sealed")
        || lower.contains("--read-truth")
        || lower.contains("sealer/truth")
        || lower.contains("fdcare_sealed_truth")
}

/// Heuristic PII detector matching `INV-P10` / `FDCARE-REF-212` (SSN, street address,
/// personal email outside URLs, labeled `Decedent:` / `Next of Kin:` / `SSN:` markers).
#[must_use]
pub fn contains_pii_text(s: &str) -> bool {
    let bytes = s.as_bytes();
    // 1. SSN pattern NNN-NN-NNNN bounded by non-digits.
    if bytes.len() >= 11 {
        for i in 0..=bytes.len() - 11 {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
            let after_ok = i + 11 == bytes.len() || !bytes[i + 11].is_ascii_digit();
            if before_ok
                && after_ok
                && bytes[i].is_ascii_digit()
                && bytes[i + 1].is_ascii_digit()
                && bytes[i + 2].is_ascii_digit()
                && bytes[i + 3] == b'-'
                && bytes[i + 4].is_ascii_digit()
                && bytes[i + 5].is_ascii_digit()
                && bytes[i + 6] == b'-'
                && bytes[i + 7].is_ascii_digit()
                && bytes[i + 8].is_ascii_digit()
                && bytes[i + 9].is_ascii_digit()
                && bytes[i + 10].is_ascii_digit()
            {
                return true;
            }
        }
    }

    // 2. Street address pattern: `<2..5 digits> <CapitalizedWord> <StreetSuffix>`.
    let tokens: Vec<&str> = s
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':'))
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.len() >= 3 {
        for win in tokens.windows(3) {
            let num_ok =
                (2..=5).contains(&win[0].len()) && win[0].bytes().all(|b| b.is_ascii_digit());
            let name_ok = win[1]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
                && win[1].len() >= 2;
            let suffix = win[2].trim_end_matches('.').to_ascii_lowercase();
            let suffix_ok = matches!(
                suffix.as_str(),
                "st" | "street"
                    | "ave"
                    | "avenue"
                    | "rd"
                    | "road"
                    | "blvd"
                    | "boulevard"
                    | "ln"
                    | "lane"
                    | "dr"
                    | "drive"
                    | "ct"
                    | "court"
            );
            if num_ok && name_ok && suffix_ok {
                return true;
            }
        }
    }

    // 3. Personal email address (`local@domain.tld`).
    if !s.contains("://") {
        for tok in &tokens {
            let trimmed = tok.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | '"'));
            if let Some((local, domain)) = trimmed.split_once('@')
                && !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && local
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
            {
                return true;
            }
        }
    }

    // 4. Labeled personal-data markers.
    let lower = s.to_ascii_lowercase();
    lower.contains("decedent:") || lower.contains("next of kin:") || lower.contains("ssn:")
}

/// Canonical `e2e:harness-selftest` script:
/// - Step 0 (`selftest-pass`): passes, asks the sealer for scores, writes evidence file.
/// - Step 1 (`selftest-fail-negative`): expected-negative step whose command exits 1 vs expected 0,
///   proving the harness records `result: "fail"`, collects failed assertions, continues to Step 2,
///   prints the log path, and produces a nonzero raw exit code.
/// - Step 2 (`selftest-refuse`): refuses with `FDCARE-REF-308` and non-empty `refusal_fix`.
#[must_use]
pub fn harness_selftest_script() -> Script {
    let pass_expect = Expect::ok()
        .with_evidence(PathPat::Exact("evidence/pass-gate.json".to_owned()))
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/kind", JsonValue::str("pass")))
        .and_then(|e| e.with_json_path("/sealer_score", JsonValue::Int(100)))
        .expect("selftest expectation is well-formed");

    let fail_expect = Expect::ok();

    let refuse_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(308))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_code", JsonValue::str("FDCARE-REF-308")))
        .expect("selftest expectation is well-formed");

    Script {
        name: "harness-selftest".to_owned(),
        description: "Self-test of the shared e2e harness: pass, expected-negative fail, and structured refusal".to_owned(),
        world_id: "sim-selftest-001".to_owned(),
        seed: 42,
        steps: vec![
            Step::new(
                "selftest-pass",
                vec![
                    "xtask".to_owned(),
                    "e2e-probe".to_owned(),
                    "pass".to_owned(),
                ],
                pass_expect,
            ),
            Step::new(
                "selftest-fail-negative",
                vec![
                    "xtask".to_owned(),
                    "e2e-probe".to_owned(),
                    "fail".to_owned(),
                ],
                fail_expect,
            ),
            Step::new(
                "selftest-refuse",
                vec![
                    "xtask".to_owned(),
                    "e2e-probe".to_owned(),
                    "refuse".to_owned(),
                    "FDCARE-REF-308".to_owned(),
                ],
                refuse_expect,
            ),
        ],
        expected_failed_steps: 1,
        golden_log_relpath: Some("xtask/tests/goldens/harness_selftest.jsonl".to_owned()),
    }
}

/// Offline `e2e:registries` script running BD-007's registry checks through the shared harness.
#[must_use]
pub fn registries_e2e_script() -> Script {
    Script {
        name: "registries".to_owned(),
        description:
            "Verify all 13 M0 registries, BLAKE3 digests, and CODEOWNERS through the shared harness"
                .to_owned(),
        world_id: "sim-registries-001".to_owned(),
        seed: 7,
        steps: vec![
            Step::new(
                "registries-check",
                vec![
                    "xtask".to_owned(),
                    "registries".to_owned(),
                    "check".to_owned(),
                ],
                Expect::ok(),
            ),
            Step::new(
                "check-registry-owners",
                vec!["xtask".to_owned(), "check-registry-owners".to_owned()],
                Expect::ok(),
            ),
            Step::new(
                "registries-digest-allowlist",
                vec![
                    "xtask".to_owned(),
                    "registries".to_owned(),
                    "digest".to_owned(),
                    "allowlist.toml".to_owned(),
                ],
                Expect::ok(),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Offline `e2e:workspace-checks` script running BD-002's static governance checks through the shared harness.
#[must_use]
pub fn workspace_checks_e2e_script() -> Script {
    Script {
        name: "workspace-checks".to_owned(),
        description: "Verify workspace toolchain pin, allowlist, contracts, layer law, deps, and Cx isolation".to_owned(),
        world_id: "sim-workspace-001".to_owned(),
        seed: 1,
        steps: vec![
            Step::new(
                "check-toolchain",
                vec!["xtask".to_owned(), "check-toolchain".to_owned()],
                Expect::ok(),
            ),
            Step::new(
                "check-allowlist",
                vec!["xtask".to_owned(), "check-allowlist".to_owned()],
                Expect::ok(),
            ),
            Step::new(
                "check-contracts",
                vec!["xtask".to_owned(), "check-contracts".to_owned()],
                Expect::ok(),
            ),
            Step::new(
                "check-layers",
                vec!["xtask".to_owned(), "check-layers".to_owned()],
                Expect::ok(),
            ),
            Step::new(
                "check-deps",
                vec!["xtask".to_owned(), "check-deps".to_owned()],
                Expect::ok(),
            ),
            Step::new(
                "check-cx",
                vec!["xtask".to_owned(), "check-cx".to_owned()],
                Expect::ok(),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Offline `e2e:stack-drift` script (`BD-020`, `GATE-SUB-01`, `GATE-PIN-BUMP`):
/// verifies clean `xtask stack drift` exit 0, planted drift (checksum & P-9 short git id) exit 6
/// with `FDCARE-REF-513` naming the offending row, clean & planted stray-Cx `xtask check-cx` exit 8
/// with `FDCARE-REF-511`, `xtask check-closure` (`GATE-SUB-01`), and `GATE-PIN-BUMP` dry run.
#[must_use]
pub fn stack_drift_e2e_script() -> Script {
    let clean_drift_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .expect("stack-drift expectation is well-formed");

    let planted_checksum_expect = Expect::ok()
        .with_exit(6)
        .with_refusal(RefusalCode::from_u16(513))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/row_id", JsonValue::str("FD-AS-00")))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("xtask stack drift")))
        .expect("stack-drift expectation is well-formed");

    let planted_short_git_expect = Expect::ok()
        .with_exit(6)
        .with_refusal(RefusalCode::from_u16(513))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/row_id", JsonValue::str("FD-FSIM-LIFT")))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("xtask stack drift")))
        .expect("stack-drift expectation is well-formed");

    let clean_cx_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/stray_cx", JsonValue::Int(0)))
        .expect("stack-drift expectation is well-formed");

    let planted_cx_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(511))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("take KernelCtl")))
        .expect("stack-drift expectation is well-formed");

    let closure_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/main_asupersync_ids", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/banned_crates", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/stray_cx", JsonValue::Int(0)))
        .expect("stack-drift expectation is well-formed");

    let pin_bump_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/touched_crates", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/max_crates", JsonValue::Int(8)))
        .expect("stack-drift expectation is well-formed");

    Script {
        name: "stack-drift".to_owned(),
        description: "Verify stack lock drift (513), Cx isolation (511), GATE-SUB-01 closure check, and GATE-PIN-BUMP dry run".to_owned(),
        world_id: "sim-stack-drift-001".to_owned(),
        seed: 20,
        steps: vec![
            Step::new(
                "stack-drift-clean",
                vec!["xtask".to_owned(), "stack".to_owned(), "drift".to_owned()],
                clean_drift_expect,
            ),
            Step::new(
                "stack-drift-planted-checksum-513",
                vec![
                    "xtask".to_owned(),
                    "stack".to_owned(),
                    "drift".to_owned(),
                    "--planted".to_owned(),
                    "checksum".to_owned(),
                ],
                planted_checksum_expect,
            ),
            Step::new(
                "stack-drift-planted-short-git-513",
                vec![
                    "xtask".to_owned(),
                    "stack".to_owned(),
                    "drift".to_owned(),
                    "--planted".to_owned(),
                    "short-git-id".to_owned(),
                ],
                planted_short_git_expect,
            ),
            Step::new(
                "check-cx-clean",
                vec!["xtask".to_owned(), "check-cx".to_owned()],
                clean_cx_expect,
            ),
            Step::new(
                "check-cx-planted-stray-cx-511",
                vec![
                    "xtask".to_owned(),
                    "check-cx".to_owned(),
                    "--planted".to_owned(),
                    "stray-cx".to_owned(),
                ],
                planted_cx_expect,
            ),
            Step::new(
                "check-closure-gate-sub-01",
                vec!["xtask".to_owned(), "check-closure".to_owned()],
                closure_expect,
            ),
            Step::new(
                "pin-bump-dry-run-gate",
                vec![
                    "xtask".to_owned(),
                    "stack".to_owned(),
                    "pin-bump-dry-run".to_owned(),
                ],
                pin_bump_expect,
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Offline `e2e:lift-check` script (`BD-022`, `BD-027`, `GATE-LIFT-01`):
/// verifies clean `xtask check-lifts` exit 0 across L-01..L-05 (17 files, 5 origin goldens, P-9
/// receipts for `FD-FSIM-LIFT` and `FD-MINE-00`), planted 1-byte lifted-file edit / stale golden /
/// missing receipt -> exit 8 with `FDCARE-REF-527` (`fix: "a new lift row or analogue"`), and
/// planted P-9 short git id -> exit 6 with `FDCARE-REF-513`.
#[must_use]
pub fn lift_check_e2e_script() -> Script {
    let clean_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/verified_lifts", JsonValue::Int(5)))
        .and_then(|e| e.with_json_path("/verified_files", JsonValue::Int(17)))
        .and_then(|e| e.with_json_path("/verified_goldens", JsonValue::Int(5)))
        .expect("lift-check expectation is well-formed");

    let lift_drift_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(527))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| {
            e.with_json_path("/refusal_fix", JsonValue::str("a new lift row or analogue"))
        })
        .expect("lift-check expectation is well-formed");

    let short_git_expect = Expect::ok()
        .with_exit(6)
        .with_refusal(RefusalCode::from_u16(513))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("xtask stack drift")))
        .expect("lift-check expectation is well-formed");

    Script {
        name: "lift-check".to_owned(),
        description: "Verify GATE-LIFT-01 (L-01..L-04 blobs, provenance, P-9 receipt, bit-exact goldens) and planted 527/513 refusals".to_owned(),
        world_id: "sim-lift-check-001".to_owned(),
        seed: 22,
        steps: vec![
            Step::new(
                "check-lifts-clean",
                vec!["xtask".to_owned(), "check-lifts".to_owned()],
                clean_expect,
            ),
            Step::new(
                "check-lifts-planted-one-byte-edit-527",
                vec![
                    "xtask".to_owned(),
                    "check-lifts".to_owned(),
                    "--planted".to_owned(),
                    "one-byte-edit".to_owned(),
                ],
                lift_drift_expect.clone(),
            ),
            Step::new(
                "check-lifts-planted-stale-golden-527",
                vec![
                    "xtask".to_owned(),
                    "check-lifts".to_owned(),
                    "--planted".to_owned(),
                    "stale-golden".to_owned(),
                ],
                lift_drift_expect.clone(),
            ),
            Step::new(
                "check-lifts-planted-missing-receipt-527",
                vec![
                    "xtask".to_owned(),
                    "check-lifts".to_owned(),
                    "--planted".to_owned(),
                    "missing-receipt".to_owned(),
                ],
                lift_drift_expect,
            ),
            Step::new(
                "check-lifts-planted-short-git-id-513",
                vec![
                    "xtask".to_owned(),
                    "check-lifts".to_owned(),
                    "--planted".to_owned(),
                    "short-git-id".to_owned(),
                ],
                short_git_expect,
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Offline `e2e:scope-checks` script (`BD-019`, `GATE-SCOPE-01`, `GATE-LAYER-01`,
/// `GATE-CONTRACT-01`):
/// runs `check-allowlist`, `check-layers`, `check-seals`, `check-contracts`, and
/// `check-registry-owners` on the clean repository (exit `0`) plus isolated temp-copy planted
/// defects for `FDCARE-REF-524`, `FDCARE-REF-525`, and `FDCARE-REF-526` (exit `8` with exact fix
/// text), writing `target/test-logs/scope-checks.jsonl`.
#[must_use]
pub fn scope_checks_e2e_script() -> Script {
    let allow_ok = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/gate_id", JsonValue::str("GATE-SCOPE-01")))
        .and_then(|e| e.with_json_path("/outcome", JsonValue::str("Passed")))
        .expect("scope-checks expectation is well-formed");

    let layers_ok = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/gate_id", JsonValue::str("GATE-LAYER-01")))
        .and_then(|e| e.with_json_path("/counts/back_edges", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/counts/score_to_simfold_edges", JsonValue::Int(0)))
        .expect("scope-checks expectation is well-formed");

    let seals_ok = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/counts/unauthorized_call_sites", JsonValue::Int(0)))
        .expect("scope-checks expectation is well-formed");

    let contracts_ok = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/gate_id", JsonValue::str("GATE-CONTRACT-01")))
        .and_then(|e| e.with_json_path("/counts/dangling_citations", JsonValue::Int(0)))
        .expect("scope-checks expectation is well-formed");

    let allow_524 = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(524))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| {
            e.with_json_path(
                "/refusal_fix",
                JsonValue::str("wait, or draft an amendment"),
            )
        })
        .expect("scope-checks expectation is well-formed");

    let layer_525 = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(525))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("move the type down")))
        .expect("scope-checks expectation is well-formed");

    let contract_526 = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(526))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("the named heading")))
        .expect("scope-checks expectation is well-formed");

    Script {
        name: "scope-checks".to_owned(),
        description: "Verify GATE-SCOPE-01, GATE-LAYER-01 (with check-seals), GATE-CONTRACT-01, check-registry-owners, and planted 524/525/526 refusals".to_owned(),
        world_id: "sim-scope-checks-001".to_owned(),
        seed: 19,
        steps: vec![
            Step::new(
                "check-allowlist-clean",
                vec!["xtask".to_owned(), "check-allowlist".to_owned()],
                allow_ok,
            ),
            Step::new(
                "check-layers-clean",
                vec!["xtask".to_owned(), "check-layers".to_owned()],
                layers_ok,
            ),
            Step::new(
                "check-seals-clean",
                vec!["xtask".to_owned(), "check-seals".to_owned()],
                seals_ok,
            ),
            Step::new(
                "check-contracts-clean",
                vec!["xtask".to_owned(), "check-contracts".to_owned()],
                contracts_ok,
            ),
            Step::new(
                "check-registry-owners-clean",
                vec!["xtask".to_owned(), "check-registry-owners".to_owned()],
                Expect::ok(),
            ),
            Step::new(
                "planted-allowlist-extra-crate-524",
                vec![
                    "xtask".to_owned(),
                    "check-allowlist".to_owned(),
                    "--planted".to_owned(),
                    "extra-crate".to_owned(),
                ],
                allow_524.clone(),
            ),
            Step::new(
                "planted-allowlist-extra-bin-524",
                vec![
                    "xtask".to_owned(),
                    "check-allowlist".to_owned(),
                    "--planted".to_owned(),
                    "extra-bin".to_owned(),
                ],
                allow_524.clone(),
            ),
            Step::new(
                "planted-allowlist-verb-above-ceiling-524",
                vec![
                    "xtask".to_owned(),
                    "check-allowlist".to_owned(),
                    "--planted".to_owned(),
                    "verb-above-ceiling".to_owned(),
                ],
                allow_524.clone(),
            ),
            Step::new(
                "planted-allowlist-13th-crate-524",
                vec![
                    "xtask".to_owned(),
                    "check-allowlist".to_owned(),
                    "--planted".to_owned(),
                    "thirteenth-crate".to_owned(),
                ],
                allow_524,
            ),
            Step::new(
                "planted-layers-back-edge-525",
                vec![
                    "xtask".to_owned(),
                    "check-layers".to_owned(),
                    "--planted".to_owned(),
                    "back-edge".to_owned(),
                ],
                layer_525.clone(),
            ),
            Step::new(
                "planted-layers-k-type-non-s0-525",
                vec![
                    "xtask".to_owned(),
                    "check-layers".to_owned(),
                    "--planted".to_owned(),
                    "k-type-non-s0".to_owned(),
                ],
                layer_525.clone(),
            ),
            Step::new(
                "planted-layers-score-simfold-525",
                vec![
                    "xtask".to_owned(),
                    "check-layers".to_owned(),
                    "--planted".to_owned(),
                    "score-simfold".to_owned(),
                ],
                layer_525.clone(),
            ),
            Step::new(
                "planted-layers-boundary-escape-525",
                vec![
                    "xtask".to_owned(),
                    "check-layers".to_owned(),
                    "--planted".to_owned(),
                    "boundary-escape".to_owned(),
                ],
                layer_525.clone(),
            ),
            Step::new(
                "planted-seals-ops-calls-contracted-525",
                vec![
                    "xtask".to_owned(),
                    "check-seals".to_owned(),
                    "--planted".to_owned(),
                    "ops-calls-contracted".to_owned(),
                ],
                layer_525,
            ),
            Step::new(
                "planted-contracts-missing-heading-526",
                vec![
                    "xtask".to_owned(),
                    "check-contracts".to_owned(),
                    "--planted".to_owned(),
                    "missing-heading".to_owned(),
                ],
                contract_526.clone(),
            ),
            Step::new(
                "planted-contracts-unknown-refusal-526",
                vec![
                    "xtask".to_owned(),
                    "check-contracts".to_owned(),
                    "--planted".to_owned(),
                    "unknown-refusal".to_owned(),
                ],
                contract_526.clone(),
            ),
            Step::new(
                "planted-contracts-missing-boundary-section-526",
                vec![
                    "xtask".to_owned(),
                    "check-contracts".to_owned(),
                    "--planted".to_owned(),
                    "missing-boundary-section".to_owned(),
                ],
                contract_526,
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Offline `e2e:lab-run` script (`BD-013`, plan §29.1, §29.5, §41):
/// runs one fresh `LabRuntime` per seed (`0..=9`) across all concrete suites (`a1`, `a2`, `b`,
/// `sec`), asserting all 12 fed oracle verdicts (`E110`) and FDC BLAKE3 trace digests, verifies
/// the 10-seed batch (40 runs) CAS-spilled trace payload, and verifies the `--planted-leak`
/// fixture exits nonzero (`8`) naming `task_leak` and `quiescence`.
#[must_use]
pub fn lab_run_e2e_script() -> Script {
    let expected_oracles = JsonValue::Array(
        crate::lab::FED_ORACLE_NAMES
            .iter()
            .map(|name| {
                let mut m = std::collections::BTreeMap::new();
                m.insert("name".to_owned(), JsonValue::str(*name));
                m.insert("ok".to_owned(), JsonValue::Bool(true));
                JsonValue::Object(m)
            })
            .collect(),
    );

    let expected_offline_skipped =
        JsonValue::Array(vec![JsonValue::str("sec_e_loopback_positive_control")]);

    let mut steps = Vec::with_capacity(12);
    for seed in 0..10u64 {
        let seed_expect = Expect::ok()
            .with_json_path("/ok", JsonValue::Bool(true))
            .and_then(|e| e.with_json_path("/asupersync_pin", JsonValue::str("0.7.0")))
            .and_then(|e| e.with_json_path("/fed_oracle_count", JsonValue::Int(12)))
            .and_then(|e| e.with_json_path("/total_runs", JsonValue::Int(4)))
            .and_then(|e| e.with_json_path("/passed_runs", JsonValue::Int(4)))
            .and_then(|e| e.with_json_path("/failed_runs", JsonValue::Int(0)))
            .and_then(|e| e.with_json_path("/sec_variant", JsonValue::str("offline_net_denied")))
            .and_then(|e| e.with_json_path("/skipped", expected_offline_skipped.clone()))
            .and_then(|e| e.with_json_path("/records/0/seed", JsonValue::Int(i128::from(seed))))
            .and_then(|e| e.with_json_path("/records/0/suite", JsonValue::str("a1")))
            .and_then(|e| e.with_json_path("/records/0/verdict", JsonValue::str("pass")))
            .and_then(|e| e.with_json_path("/records/0/quiescent", JsonValue::Bool(true)))
            .and_then(|e| e.with_json_path("/records/0/oracle_count", JsonValue::Int(12)))
            .and_then(|e| e.with_json_path("/records/0/oracles", expected_oracles.clone()))
            .and_then(|e| e.with_json_path("/records/1/suite", JsonValue::str("a2")))
            .and_then(|e| e.with_json_path("/records/1/verdict", JsonValue::str("pass")))
            .and_then(|e| e.with_json_path("/records/1/oracle_count", JsonValue::Int(12)))
            .and_then(|e| e.with_json_path("/records/2/suite", JsonValue::str("b")))
            .and_then(|e| e.with_json_path("/records/2/verdict", JsonValue::str("pass")))
            .and_then(|e| e.with_json_path("/records/2/oracle_count", JsonValue::Int(12)))
            .and_then(|e| e.with_json_path("/records/3/suite", JsonValue::str("sec")))
            .and_then(|e| e.with_json_path("/records/3/verdict", JsonValue::str("pass")))
            .and_then(|e| e.with_json_path("/records/3/oracle_count", JsonValue::Int(12)))
            .and_then(|e| {
                e.with_json_path("/records/3/sec_variant", JsonValue::str("offline_net_denied"))
            })
            .and_then(|e| e.with_json_path("/records/3/skipped", expected_offline_skipped.clone()))
            .expect("lab-run per-seed expectation is well-formed");

        steps.push(Step::new(
            format!("lab-seed-{seed}"),
            vec![
                "xtask".to_owned(),
                "lab-run".to_owned(),
                "--suite".to_owned(),
                "all".to_owned(),
                "--seed".to_owned(),
                seed.to_string(),
                "--json".to_owned(),
            ],
            seed_expect,
        ));
    }

    let batch_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/asupersync_pin", JsonValue::str("0.7.0")))
        .and_then(|e| e.with_json_path("/fed_oracle_count", JsonValue::Int(12)))
        .and_then(|e| e.with_json_path("/total_runs", JsonValue::Int(40)))
        .and_then(|e| e.with_json_path("/passed_runs", JsonValue::Int(40)))
        .and_then(|e| e.with_json_path("/failed_runs", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/sec_variant", JsonValue::str("offline_net_denied")))
        .and_then(|e| e.with_json_path("/skipped", expected_offline_skipped))
        .map(|e| e.with_evidence(PathPat::CasDigest))
        .expect("lab-run batch expectation is well-formed");

    steps.push(Step::new(
        "lab-batch-0-9",
        vec![
            "xtask".to_owned(),
            "lab-run".to_owned(),
            "--suite".to_owned(),
            "all".to_owned(),
            "--seeds".to_owned(),
            "0..9".to_owned(),
            "--json".to_owned(),
        ],
        batch_expect,
    ));

    let planted_leak_expect = Expect::ok()
        .with_exit(8)
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/planted_leak", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/fed_oracle_count", JsonValue::Int(12)))
        .and_then(|e| e.with_json_path("/total_runs", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/passed_runs", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/failed_runs", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/first_failure/seed", JsonValue::Int(17)))
        .and_then(|e| {
            e.with_json_path(
                "/first_failure/failed_oracles/0",
                JsonValue::str("task_leak"),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/first_failure/failed_oracles/1",
                JsonValue::str("quiescence"),
            )
        })
        .and_then(|e| e.with_json_path("/records/0/verdict", JsonValue::str("fail")))
        .and_then(|e| e.with_json_path("/records/0/quiescent", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/records/0/oracle_count", JsonValue::Int(12)))
        .expect("lab-run planted-leak expectation is well-formed");

    steps.push(Step::new(
        "lab-planted-leak",
        vec![
            "xtask".to_owned(),
            "lab-run".to_owned(),
            "--suite".to_owned(),
            "a1".to_owned(),
            "--seed".to_owned(),
            "17".to_owned(),
            "--planted-leak".to_owned(),
            "--json".to_owned(),
        ],
        planted_leak_expect,
    ));

    Script {
        name: "lab-run".to_owned(),
        description: "Run deterministic LabRuntime harness per seed (0..9) across a1/a2/b/sec with 12 fed oracles and planted-leak failure check".to_owned(),
        world_id: "sim-lab-run-001".to_owned(),
        seed: 13,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Return every registered e2e script in deterministic alphabetical order by name.
#[must_use]
pub fn registered_scripts() -> Vec<Script> {
    let mut scripts = vec![
        harness_selftest_script(),
        lab_run_e2e_script(),
        lift_check_e2e_script(),
        registries_e2e_script(),
        scope_checks_e2e_script(),
        stack_drift_e2e_script(),
        workspace_checks_e2e_script(),
    ];
    scripts.sort_by(|a, b| a.name.cmp(&b.name));
    scripts
}

/// Return the sorted list of registered script names.
#[must_use]
pub fn registered_script_names() -> Vec<String> {
    registered_scripts().into_iter().map(|s| s.name).collect()
}

/// Look up a registered script by name, returning a structured `FDCARE-REF-346` refusal listing
/// all registered scripts if `<name>` is unknown.
pub fn find_script(name: &str) -> Result<Script, UnknownScriptError> {
    let normalized = name.strip_prefix("e2e:").unwrap_or(name);
    let scripts = registered_scripts();
    if let Some(found) = scripts.iter().find(|s| s.name == normalized) {
        return Ok(found.clone());
    }
    let names: Vec<String> = scripts.into_iter().map(|s| s.name).collect();
    let fix = format!("run `xtask e2e <name>` with one of: {}", names.join(", "));
    Err(UnknownScriptError {
        requested: name.to_owned(),
        registered: names,
        refusal_code: "FDCARE-REF-346",
        exit_code: 2,
        fix,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harness_selftest_expectations_include_all_required_json_paths() {
        let script = harness_selftest_script();
        assert_eq!(script.steps.len(), 3);

        let pass_paths: Vec<&str> = script.steps[0]
            .expect
            .json_paths
            .iter()
            .map(|(ptr, _)| ptr.as_str())
            .collect();
        assert!(
            pass_paths.contains(&"/ok"),
            "selftest-pass missing /ok expectation: {pass_paths:?}"
        );
        assert!(
            pass_paths.contains(&"/kind"),
            "selftest-pass missing /kind expectation: {pass_paths:?}"
        );
        assert!(
            pass_paths.contains(&"/sealer_score"),
            "selftest-pass missing /sealer_score expectation: {pass_paths:?}"
        );

        let refuse_paths: Vec<&str> = script.steps[2]
            .expect
            .json_paths
            .iter()
            .map(|(ptr, _)| ptr.as_str())
            .collect();
        assert!(
            refuse_paths.contains(&"/ok"),
            "selftest-refuse missing /ok expectation: {refuse_paths:?}"
        );
        assert!(
            refuse_paths.contains(&"/refusal_code"),
            "selftest-refuse missing /refusal_code expectation: {refuse_paths:?}"
        );
    }
}
