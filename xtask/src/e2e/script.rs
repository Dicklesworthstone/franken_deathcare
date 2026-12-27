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
    /// The step's record also says what was run on what: the revision, the compiled xtask's BLAKE3 and the
    /// `inputs_digest` the command prints, as one assertion that fails when the binary or the digest is missing.
    pub provenance: bool,
}

impl Step {
    #[must_use]
    pub fn new(name: impl Into<String>, argv: Vec<String>, expect: Expect) -> Self {
        Self {
            name: name.into(),
            argv,
            stdin: None,
            expect,
            provenance: false,
        }
    }

    #[must_use]
    pub fn with_stdin(mut self, stdin: Bytes) -> Self {
        self.stdin = Some(stdin);
        self
    }

    /// Records the build and the command's `inputs_digest` with the step (see [`Step::provenance`]).
    #[must_use]
    pub fn with_provenance(mut self) -> Self {
        self.provenance = true;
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

/// Exercise the signed CLI and generated surfaces on the same input as the
/// scope check. A development pass must not mask any individual exit blocker.
fn m0_command_scope_script() -> Script {
    use fdcare_core::registry::{canonical_digest, parse_toml};
    let doc = parse_toml(include_str!("../../../registries/verbs.toml")).expect("verb registry");
    let inventory = crate::scope::command_scope::assess(&doc);
    let digest = canonical_digest(&doc).to_hex();
    let argv = |line: &str| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    let input = || PathPat::Exact("registries/verbs.toml".into());
    let mut counts = Expect::ok().with_evidence(input());
    for (key, count) in [
        ("required_m0", 66),
        ("active_required_m0", inventory.active),
        ("extra_active_m0", 2),
        ("proposed_m0", inventory.proposed.len()),
        ("missing_m0", 0),
    ] {
        counts = counts.with_json_path(&format!("/counts/{key}"), JsonValue::Int(count as i128))
            .expect("command count");
    }
    let mut strict = counts.clone().with_exit(8).with_refusal(RefusalCode::from_u16(524))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/counts/findings", JsonValue::Int(inventory.proposed.len() as i128)))
        .expect("strict failure");
    for (i, (name, owner)) in inventory.proposed.iter().enumerate() {
        strict = strict.with_json_path(&format!("/findings/{i}/detail"),
            JsonValue::str(format!("proposed M0 command {name} ({owner})"))).expect("proposal detail");
    }
    let refused = Expect::ok().with_exit(8).with_refusal(RefusalCode::from_u16(524))
        .with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-524"))
        .expect("unadmitted command").with_evidence(input());
    let mut steps = vec![
        Step::new("development-inventory", argv("xtask check-allowlist --json"),
            counts.with_json_path("/ok", JsonValue::Bool(true)).expect("development check")),
        Step::new("strict-unresolved", argv("xtask check-allowlist --strict-m0-commands --json"), strict),
        Step::new("help-docs-completions-and-mcp", argv("xtask check-parity --json"),
            Expect::ok().with_evidence(input())
                .with_json_path("/verbs_digest", JsonValue::str(digest.clone()))
                .and_then(|e| e.with_json_path("/active_m0_verbs", JsonValue::Int((inventory.active+2) as i128)))
                .and_then(|e| e.with_json_path("/drift_count", JsonValue::Int(0)))
                .and_then(|e| e.with_json_path("/robot_docs_topics_checked", JsonValue::Int(12)))
                .and_then(|e| e.with_json_path("/refusal_pages_checked", JsonValue::Int(12)))
                .and_then(|e| e.with_json_path("/active_refusals_checked", JsonValue::Int(360)))
                .and_then(|e| e.with_json_path("/dual_run_byte_identical", JsonValue::Bool(true)))
                .expect("parity checks")),
        Step::new("discover-active", argv("fdcare capabilities --json"),
            Expect::ok().with_evidence(input())
                .with_json_path("/data/capabilities/versions/verbs_digest", JsonValue::str(digest))
                .and_then(|e| e.with_json_path("/data/capabilities/real_lane", JsonValue::str("closed")))
                .and_then(|e| e.with_json_path("/data/capabilities/mandate", JsonValue::Null))
                .expect("discovery checks")),
        Step::new("zero-reserved-acts", argv("fdcare next --count 1 --json"),
            Expect::ok().with_exit(4)
                .with_json_path("/data/next/reserved_acts_proposed", JsonValue::str("0"))
                .expect("reserved acts")),
        Step::new("reserved-act-refused", argv("fdcare act attest DispositionReleased --json"), refused.clone()),
        Step::new("real-refused", argv("fdcare --world real-prod-001 why 527 --json"),
            Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(325))
                .with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-325")).expect("real refusal")),
    ];
    for name in inventory.proposed.iter().map(|&(name, _)| name)
        .chain(["support check", "data import review", "data release plan"]) {
        steps.push(Step::new(format!("refuse-{}", name.replace(' ', "-")),
            argv(&format!("fdcare {name} --json")), refused.clone()));
    }
    Script {
        name: "m0-command-scope".into(),
        description: "Check M0 admission, pending names, generated surfaces and operator exclusions".into(),
        world_id: "sim-command-scope-001".into(),
        seed: 100,
        steps,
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
                e.with_json_path(
                    "/records/3/sec_variant",
                    JsonValue::str("offline_net_denied"),
                )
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

/// Offline `e2e:wp-14-m0` composed end-to-end script (`fdc-program-upi.1.92`, WP-14 M0):
/// composes real landed crates end to end over a shared isolated Sim sandbox (`sim-wp14-m0-001`,
/// seed `51`, zero mocks, zero network, zero PII):
/// 1. `bd052-decedent-gen`: out-of-process `fdcare-sealer decedent-gen` (`INV-P1`) emits
///    `wp14/decedents.fdsb` (`FMT-SYNDEC-BATCH-1`, ids and counts only).
/// 2. `bd051-ops-known-answers`: `fdcare-world::ops` consumes `wp14/decedents.fdsb`, schedules
///    those live synthetic cases, verifies all `GATE-OPS-01` known answers (`KA-DC-1`, `KA-DC-30`,
///    FS-1 cooler, Erlang-A, `KA-DC-27`, `KA-DC-28`, `KA-DC-31`, FL trust), and writes
///    `wp14/ops-gate-01.json`.
/// 3. `bd008-authz-packet-handoff`: `fdcare-world::authz` consumes `wp14/decedents.fdsb` and
///    `wp14/ops-gate-01.json` over live `registries/{reserved_acts,interlocks}.toml`, preparing a
///    non-minting `ActPacketDraft` (`DispositionReleased` / `retort`) to `wp14/act-packet.json`.
/// 4. `bd031-ledger-register-and-replay`: `fdcare-ledger` commits all three artifacts into a real
///    on-disk filesystem `Store` across `Custody`/`Reservation`/`Effect` with cross-cell deps,
///    cold-reopens from disk, verifies all chains, and runs bit-identical dual replay to
///    `wp14/ledger-replay.json`.
/// 5. Negative & hard-rule probes: `152` (`CapabilityMismatch`), `153` (`InfeasibleItinerary`),
///    `215` (planted name field refused by `fdcare-sealer`), `340` (`ReservedActByAgent`), and
///    `325` (`Real closed`).
#[must_use]
pub fn wp14_m0_e2e_script() -> Script {
    let retort_source = fdcare_core::ids::Digest32::blake3(include_bytes!(
        "../../../crates/fdcare-world/src/ops/retort.rs"
    ))
    .to_hex();
    let decedents_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/sealer_boundary", JsonValue::str("out_of_process")))
        .and_then(|e| e.with_json_path("/format", JsonValue::str("FMT-SYNDEC-BATCH-1")))
        .and_then(|e| e.with_json_path("/count", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/audit_zero_pii", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp14/decedents.fdsb".to_owned())))
        .expect("wp14-m0 decedent-gen expectation is well-formed");

    let ops_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/gate_id", JsonValue::str("GATE-OPS-01")))
        .and_then(|e| e.with_json_path("/decedents_consumed", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/synthetic_cases_scheduled", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/ka_dc_1_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/ka_dc_30_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/fs1_cooler_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/erlang_a_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/ka_dc_27_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/ka_dc_28_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/role", JsonValue::str("proposal")))
        .and_then(|e| e.with_json_path("/retort_source", JsonValue::str(retort_source)))
        .and_then(|e| e.with_json_path("/two_large/ready", JsonValue::Int(300)))
        .and_then(|e| e.with_json_path("/two_large/first", JsonValue::Int(60)))
        .and_then(|e| e.with_json_path("/two_large/finish", JsonValue::Int(480)))
        .and_then(|e| e.with_json_path("/two_large/therms", JsonValue::Int(45)))
        .and_then(|e| e.with_json_path("/two_large/eager_therms", JsonValue::Int(66)))
        .and_then(|e| e.with_json_path("/long_preheat/ready", JsonValue::Int(301)))
        .and_then(|e| e.with_json_path("/long_preheat/preheat", JsonValue::Int(90)))
        .and_then(|e| e.with_json_path("/long_preheat/hold", JsonValue::Int(30)))
        .and_then(|e| e.with_json_path("/long_preheat/first", JsonValue::Int(91)))
        .and_then(|e| e.with_json_path("/long_preheat/finish", JsonValue::Int(481)))
        .and_then(|e| e.with_json_path("/long_preheat/therms", JsonValue::Int(45)))
        .and_then(|e| e.with_json_path("/long_preheat/eager_finish", JsonValue::Int(540)))
        .and_then(|e| e.with_json_path("/ka_dc_31_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/fl_trust_ok", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp14/ops-gate-01.json".to_owned())))
        .expect("wp14-m0 ops expectation is well-formed");

    let authz_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/mints_human_act", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/act_id", JsonValue::str("DispositionReleased")))
        .and_then(|e| e.with_json_path("/jurisdiction", JsonValue::str("US-TX")))
        .and_then(|e| e.with_json_path("/stage", JsonValue::str("retort")))
        .and_then(|e| e.with_json_path("/resolved_indeterminate", JsonValue::Bool(false)))
        .map(|e| e.with_evidence(PathPat::Exact("wp14/act-packet.json".to_owned())))
        .expect("wp14-m0 authz expectation is well-formed");

    let ledger_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/records_committed", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/verified_records", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/replayed_records", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/cells_verified", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/chain_audit_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/cold_replay_bit_identical", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp14/ledger-replay.json".to_owned())))
        .expect("wp14-m0 ledger expectation is well-formed");

    let refuse_152_expect = Expect::ok()
        .with_exit(3)
        .with_refusal(RefusalCode::from_u16(152))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| {
            e.with_json_path(
                "/refusal_fix",
                JsonValue::str("fdcare ops capacity show --class C"),
            )
        })
        .expect("wp14-m0 152 expectation is well-formed");

    let refuse_153_expect = Expect::ok()
        .with_exit(3)
        .with_refusal(RefusalCode::from_u16(153))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/slot_deficit", JsonValue::Int(1)))
        .and_then(|e| {
            e.with_json_path(
                "/refusal_fix",
                JsonValue::str("fdcare ops card <cand> --witness"),
            )
        })
        .expect("wp14-m0 153 expectation is well-formed");

    let refuse_215_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(215))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| {
            e.with_json_path(
                "/refusal_fix",
                JsonValue::str(
                    "write the `TenantDecedentKey` only; personal data stay in the tenant vault (INV-P10)",
                ),
            )
        })
        .expect("wp14-m0 215 expectation is well-formed");

    let refuse_340_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(340))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/act_id", JsonValue::str("DispositionReleased")))
        .and_then(|e| {
            e.with_json_path(
                "/refusal_fix",
                JsonValue::str("fdcare act packet Unit DispositionReleased"),
            )
        })
        .expect("wp14-m0 340 expectation is well-formed");

    let refuse_325_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(325))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("fdcare world list")))
        .expect("wp14-m0 325 expectation is well-formed");

    Script {
        name: "wp-14-m0".to_owned(),
        description: "WP-14 M0 composed e2e: BD-052 sealer decedents -> BD-051 GATE-OPS-01 ops -> BD-008 authz packet -> BD-031 ledger cold replay + 152/153/215/340/325 refusals".to_owned(),
        world_id: "sim-wp14-m0-001".to_owned(),
        seed: 51,
        steps: vec![
            Step::new(
                "bd052-decedent-gen",
                vec![
                    "xtask".to_owned(),
                    "wp14-m0".to_owned(),
                    "decedent-gen".to_owned(),
                    "--count".to_owned(),
                    "4".to_owned(),
                    "--out".to_owned(),
                    "wp14/decedents.fdsb".to_owned(),
                ],
                decedents_expect,
            ),
            Step::new(
                "bd051-ops-known-answers",
                vec![
                    "xtask".to_owned(),
                    "wp14-m0".to_owned(),
                    "ops-gate".to_owned(),
                    "--decedents".to_owned(),
                    "wp14/decedents.fdsb".to_owned(),
                    "--out".to_owned(),
                    "wp14/ops-gate-01.json".to_owned(),
                ],
                ops_expect,
            ),
            Step::new(
                "bd008-authz-packet-handoff",
                vec![
                    "xtask".to_owned(),
                    "wp14-m0".to_owned(),
                    "authz-packet".to_owned(),
                    "--decedents".to_owned(),
                    "wp14/decedents.fdsb".to_owned(),
                    "--ops".to_owned(),
                    "wp14/ops-gate-01.json".to_owned(),
                    "--out".to_owned(),
                    "wp14/act-packet.json".to_owned(),
                ],
                authz_expect,
            ),
            Step::new(
                "bd031-ledger-register-and-replay",
                vec![
                    "xtask".to_owned(),
                    "wp14-m0".to_owned(),
                    "ledger-commit".to_owned(),
                    "--decedents".to_owned(),
                    "wp14/decedents.fdsb".to_owned(),
                    "--ops".to_owned(),
                    "wp14/ops-gate-01.json".to_owned(),
                    "--packet".to_owned(),
                    "wp14/act-packet.json".to_owned(),
                    "--ledger-dir".to_owned(),
                    "wp14/ledger".to_owned(),
                    "--out".to_owned(),
                    "wp14/ledger-replay.json".to_owned(),
                ],
                ledger_expect,
            ),
            Step::new(
                "neg-bd051-capability-mismatch-152",
                vec![
                    "xtask".to_owned(),
                    "wp14-m0".to_owned(),
                    "refuse-152".to_owned(),
                ],
                refuse_152_expect,
            ),
            Step::new(
                "neg-bd051-infeasible-itinerary-153",
                vec![
                    "xtask".to_owned(),
                    "wp14-m0".to_owned(),
                    "refuse-153".to_owned(),
                ],
                refuse_153_expect,
            ),
            Step::new(
                "neg-bd052-planted-pii-name-215",
                vec![
                    "xtask".to_owned(),
                    "wp14-m0".to_owned(),
                    "decedent-gen".to_owned(),
                    "--count".to_owned(),
                    "1".to_owned(),
                    "--planted-name".to_owned(),
                ],
                refuse_215_expect,
            ),
            Step::new(
                "hard-rule-reserved-act-by-agent-340",
                vec![
                    "xtask".to_owned(),
                    "wp14-m0".to_owned(),
                    "refuse-340".to_owned(),
                ],
                refuse_340_expect,
            ),
            Step::new(
                "hard-rule-real-lane-closed-325",
                vec![
                    "xtask".to_owned(),
                    "wp14-m0".to_owned(),
                    "refuse-325".to_owned(),
                ],
                refuse_325_expect,
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Offline `e2e:asks` script (`BD-024`, plan §31.6, §33.11, ADR-UA-01, INV-UA-1):
/// verifies `registries/upstream_asks.toml` (`FMT-ASK-1`, 62 expanded rows), exact
/// `--needed-by M2` filtering, and planted negative defects on isolated temp copies.
#[must_use]
pub fn asks_e2e_script() -> Script {
    let clean_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/format", JsonValue::str("FMT-ASK-1")))
        .and_then(|e| e.with_json_path("/total_asks", JsonValue::Int(62)))
        .and_then(|e| e.with_json_path("/active_asks", JsonValue::Int(62)))
        .and_then(|e| e.with_json_path("/verified_citations", JsonValue::Int(62)))
        .expect("asks clean expectation is well-formed");

    let expected_m2_ids = JsonValue::Array(vec![
        JsonValue::str("UA-FSIM-01"),
        JsonValue::str("UA-FSIM-02"),
        JsonValue::str("UA-FSIM-03"),
        JsonValue::str("UA-FSIM-19"),
        JsonValue::str("UA-FSQL-1"),
        JsonValue::str("UA-SUITE-1"),
    ]);

    let m2_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/filter_needed_by", JsonValue::str("M2")))
        .and_then(|e| e.with_json_path("/total_matched", JsonValue::Int(6)))
        .and_then(|e| e.with_json_path("/ids", expected_m2_ids))
        .expect("asks --needed-by M2 expectation is well-formed");

    let planted_cases: &[(&str, &str, &str)] = &[
        ("missing-fallback", "ask.fallback.empty", "UA-FSIM-91"),
        ("bad-milestone", "ask.needed.invalid", "UA-FSIM-92"),
        ("duplicate-id", "ask.id.duplicate", "UA-AS-1"),
        ("unexpanded-multi-id", "ask.id.unexpanded", "UA-FSIM-94/95"),
        ("missing-citation", "ask.citation.missing", "UA-FSIM-93"),
        ("unknown-repo", "ask.repo.unknown", "UA-SPEC-97"),
        (
            "missing-m0-bead",
            "ask.needed_m0_m1.missing_bead",
            "UA-SUITE-98",
        ),
        ("sibling-edit", "ask.sibling_edit.forbidden", "UA-FSIM-99"),
        ("dangling-ref", "ask.ref.dangling", "UA-FSIM-999"),
    ];

    let mut steps = Vec::with_capacity(2 + planted_cases.len());
    steps.push(Step::new(
        "asks-check-clean",
        vec![
            "xtask".to_owned(),
            "asks".to_owned(),
            "check".to_owned(),
            "--json".to_owned(),
        ],
        clean_expect,
    ));
    steps.push(Step::new(
        "asks-filter-needed-by-m2",
        vec![
            "xtask".to_owned(),
            "asks".to_owned(),
            "--needed-by".to_owned(),
            "M2".to_owned(),
            "--json".to_owned(),
        ],
        m2_expect,
    ));

    for &(kind, expected_rule, expected_row) in planted_cases {
        let expect = Expect::ok()
            .with_exit(8)
            .with_refusal(RefusalCode::from_u16(526))
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|e| e.with_json_path("/planted_kind", JsonValue::str(kind)))
            .and_then(|e| e.with_json_path("/rule", JsonValue::str(expected_rule)))
            .and_then(|e| e.with_json_path("/row_id", JsonValue::str(expected_row)))
            .expect("asks planted expectation is well-formed");

        steps.push(Step::new(
            format!("asks-planted-{kind}"),
            vec![
                "xtask".to_owned(),
                "asks".to_owned(),
                "--planted".to_owned(),
                kind.to_owned(),
                "--json".to_owned(),
            ],
            expect,
        ));
    }

    Script {
        name: "asks".to_owned(),
        description: "Verify FMT-ASK-1 upstream_asks.toml (62 rows), --needed-by M2 filter, and planted negative defects naming row and rule".to_owned(),
        world_id: "sim-asks-001".to_owned(),
        seed: 24,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Offline `e2e:why` script (`BD-028`, `GATE-REG-01`, plan §11.4–§11.5, App. H.3, App. I):
/// runs `xtask check-refusals --json` (both-ways comparison across `registries/refusals.toml`,
/// `robot-docs`, Appendix I, plan tables via `refusal_catalog.py`, and workspace source scanner),
/// executes `fdcare why <code> --json` across 30 codes spanning all eight exit families (`2..=9`)
/// verifying exit, family, recovery, and verbatim fix text against the registry, tests the
/// `refusal explain` alias, tombstone `181`, unknown code `999` (`FDCARE-REF-346`), Real-lane
/// refusal (`FDCARE-REF-325`), `robot-docs refusals|exit-codes`, and planted negatives.
#[must_use]
pub fn why_e2e_script() -> Script {
    let catalog = fdcare_core::refusal::RefusalCatalog::embedded_m0();
    let mut steps = Vec::new();

    // Step 0: GATE-REG-01 both-ways check + workspace refusal scanner.
    let gate_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-REG-01")))
        .and_then(|e| e.with_json_path("/active_codes", JsonValue::Int(360)))
        .and_then(|e| e.with_json_path("/tombstoned_codes", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/families", JsonValue::Int(71)))
        .and_then(|e| e.with_json_path("/mismatches", JsonValue::Int(0)))
        .expect("why gate-reg-01 expectation");
    steps.push(Step::new(
        "gate-reg-01-check-refusals",
        vec![
            "xtask".to_owned(),
            "check-refusals".to_owned(),
            "--json".to_owned(),
        ],
        gate_expect,
    ));

    // Steps 1..=30: `fdcare why <code> --json` for 30 codes across all exit families (2..=9).
    for code in crate::refusals::WHY_GOLDEN_30_CODES {
        let entry = catalog
            .get_active(code)
            .expect("WHY_GOLDEN_30_CODES contains only active registry codes");
        let code_expect = Expect::ok()
            .with_json_path("/v", JsonValue::str("1.0"))
            .and_then(|e| e.with_json_path("/verb", JsonValue::str("why")))
            .and_then(|e| e.with_json_path("/data/why/id", JsonValue::str(&entry.id)))
            .and_then(|e| e.with_json_path("/data/why/code", JsonValue::str(code.to_string())))
            .and_then(|e| e.with_json_path("/data/why/name", JsonValue::str(&entry.name)))
            .and_then(|e| e.with_json_path("/data/why/family", JsonValue::str(&entry.family)))
            .and_then(|e| {
                e.with_json_path(
                    "/data/why/exit",
                    JsonValue::str(entry.exit.as_u8().to_string()),
                )
            })
            .and_then(|e| {
                e.with_json_path(
                    "/data/why/recovery_class",
                    JsonValue::str(entry.recovery.kind_name()),
                )
            })
            .and_then(|e| e.with_json_path("/data/why/fix_hint", JsonValue::str(&entry.fix_hint)))
            .expect("why code expectation");
        steps.push(Step::new(
            format!("why-{code:03}"),
            vec![
                "fdcare".to_owned(),
                "why".to_owned(),
                code.to_string(),
                "--json".to_owned(),
            ],
            code_expect,
        ));
    }

    // Alias parity: `fdcare refusal explain 340 --json`.
    let e340 = catalog.get_active(340).expect("340 active");
    let alias_expect = Expect::ok()
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| e.with_json_path("/data/why/id", JsonValue::str("FDCARE-REF-340")))
        .and_then(|e| e.with_json_path("/data/why/family", JsonValue::str("AUTH-SAFE")))
        .and_then(|e| e.with_json_path("/data/why/exit", JsonValue::str("7")))
        .and_then(|e| e.with_json_path("/data/why/fix_hint", JsonValue::str(&e340.fix_hint)))
        .expect("why alias expectation");
    steps.push(Step::new(
        "alias-refusal-explain-340",
        vec![
            "fdcare".to_owned(),
            "refusal".to_owned(),
            "explain".to_owned(),
            "FDCARE-REF-340".to_owned(),
            "--json".to_owned(),
        ],
        alias_expect,
    ));

    // Tombstone lookup: `fdcare why 181 --json` -> superseded_by 533.
    let tomb_expect = Expect::ok()
        .with_json_path("/data/why/id", JsonValue::str("FDCARE-REF-181")) // refusal-scan: planted-negative
        .and_then(|e| e.with_json_path("/data/why/status", JsonValue::str("tombstoned")))
        .and_then(|e| e.with_json_path("/data/why/superseded_by", JsonValue::str("FDCARE-REF-533")))
        .expect("why tombstone expectation");
    steps.push(Step::new(
        "why-tombstone-181",
        vec![
            "fdcare".to_owned(),
            "why".to_owned(),
            "181".to_owned(),
            "--json".to_owned(),
        ],
        tomb_expect,
    ));

    // Unknown code: `fdcare why 999 --json` -> FDCARE-REF-346 (exit 2) with nearest codes.
    let unk_expect = Expect::ok()
        .with_exit(2)
        .with_refusal(RefusalCode::from_u16(346))
        .with_json_path("/status", JsonValue::str("refused"))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(2)))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-346")))
        .and_then(|e| e.with_json_path("/refusal/family", JsonValue::str("AUTH-USAGE")))
        .expect("why unknown code expectation");
    steps.push(Step::new(
        "why-unknown-999-refused-346",
        vec![
            "fdcare".to_owned(),
            "why".to_owned(),
            "999".to_owned(),
            "--json".to_owned(),
        ],
        unk_expect,
    ));

    // Real-world guard: `fdcare --world real-prod-001 why 340 --json` -> FDCARE-REF-325 (exit 7).
    let real_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(325))
        .with_json_path("/status", JsonValue::str("refused"))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(7)))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-325")))
        .and_then(|e| e.with_json_path("/refusal/fix_cmd/verb", JsonValue::str("world list")))
        .expect("why real world expectation");
    steps.push(Step::new(
        "why-real-world-refused-325",
        vec![
            "fdcare".to_owned(),
            "--world".to_owned(),
            "real-prod-001".to_owned(),
            "why".to_owned(),
            "340".to_owned(),
            "--json".to_owned(),
        ],
        real_expect,
    ));

    // Generated robot-docs hooks (sealed FMT-ENV-1 envelopes <= 32 KiB).
    let rd_ref_expect = Expect::ok()
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| {
            e.with_json_path(
                "/data/robot_docs/schema",
                JsonValue::str("fdcare.robot_docs.refusals/1"),
            )
        })
        .and_then(|e| e.with_json_path("/data/robot_docs/active_count", JsonValue::str("360")))
        .and_then(|e| e.with_json_path("/data/robot_docs/tombstoned_count", JsonValue::str("4")))
        .expect("robot-docs refusals expectation");
    steps.push(Step::new(
        "robot-docs-refusals",
        vec![
            "fdcare".to_owned(),
            "robot-docs".to_owned(),
            "refusals".to_owned(),
            "--json".to_owned(),
        ],
        rd_ref_expect,
    ));
    let rd_ex_expect = Expect::ok()
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| {
            e.with_json_path(
                "/data/robot_docs/schema",
                JsonValue::str("fdcare.robot_docs.exit_codes/1"),
            )
        })
        .and_then(|e| e.with_json_path("/data/robot_docs/family_count", JsonValue::str("71")))
        .expect("robot-docs exit-codes expectation");
    steps.push(Step::new(
        "robot-docs-exit-codes",
        vec![
            "fdcare".to_owned(),
            "robot-docs".to_owned(),
            "exit-codes".to_owned(),
            "--json".to_owned(),
        ],
        rd_ex_expect,
    ));

    // Planted negatives via `xtask check-refusals --planted <case> --json` (isolated temp copies).
    for planted in ["row-with-exit", "unregistered-code", "wrong-exit-enum"] {
        let planted_expect = Expect::ok()
            .with_exit(8)
            .with_refusal(RefusalCode::from_u16(526))
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|e| e.with_json_path("/planted", JsonValue::str(planted)))
            .expect("planted check-refusals expectation");
        steps.push(Step::new(
            format!("planted-{planted}"),
            vec![
                "xtask".to_owned(),
                "check-refusals".to_owned(),
                "--planted".to_owned(),
                planted.to_owned(),
                "--json".to_owned(),
            ],
            planted_expect,
        ));
    }

    Script {
        name: "why".to_owned(),
        description:
            "BD-028 GATE-REG-01 both-ways check, workspace refusal scanner, and 30-code fdcare why golden across exits 2..=9"
                .to_owned(),
        world_id: "sim-why-001".to_owned(),
        seed: 28,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Built-in e2e script `scope-status` (`BD-060`, `GATE-SCOPE-01`): the scope and stack read verbs.
///
/// `fdcare scope status` shows the active `allow-M0` row within its 12-main-crate ceiling; `crate contract`
/// shows an admitted crate's nine headings and refuses an unlisted crate `524`; a planted verb above the
/// active row (`mandate show`, M2) refuses `524`; `stack show` lists the pinned lock read-only and
/// `xtask stack drift` still reports zero drift afterwards; a Real world refuses `325`.
#[must_use]
pub fn scope_status_e2e_script() -> Script {
    let f = |args: &[&str]| -> Vec<String> {
        std::iter::once("fdcare")
            .chain(args.iter().copied())
            .map(str::to_owned)
            .collect()
    };
    let status = Expect::ok()
        .with_json_path("/verb", JsonValue::str("scope status"))
        .and_then(|e| e.with_json_path("/data/scope/active_milestone", JsonValue::str("M0")))
        .and_then(|e| e.with_json_path("/data/scope/row", JsonValue::str("allow-M0")))
        .and_then(|e| e.with_json_path("/data/scope/max_main_crates", JsonValue::str("12")))
        .and_then(|e| e.with_json_path("/data/scope/within_ceiling", JsonValue::Bool(true)))
        .expect("scope-status expectation");
    let contract = |name: &str| {
        Expect::ok()
            .with_json_path("/verb", JsonValue::str("crate contract"))
            .and_then(|e| e.with_json_path("/data/contract/crate", JsonValue::str(name)))
            .and_then(|e| e.with_json_path("/data/contract/headings", JsonValue::str("9")))
            .expect("crate-contract expectation")
    };
    let refuse_524 = || {
        Expect::ok()
            .with_exit(8)
            .with_refusal(RefusalCode::from_u16(524))
            .with_json_path("/exit", JsonValue::Int(8))
            .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-524")))
            .and_then(|e| {
                e.with_json_path(
                    "/refusal/fix_hint",
                    JsonValue::str("wait, or draft an amendment"),
                )
            })
            .expect("scope-status 524 expectation")
    };
    let stack = Expect::ok()
        .with_json_path("/verb", JsonValue::str("stack show"))
        .and_then(|e| e.with_json_path("/data/stack/read_only", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/data/stack/rows/0/id", JsonValue::str("FD-RUST-00")))
        .expect("stack-show expectation");
    let real = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(325))
        .with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-325"))
        .expect("real-world expectation");
    Script {
        name: "scope-status".to_owned(),
        description: "BD-060 scope status (allow-M0 within 12 main crates), crate contract (9 headings; unlisted 524), planted verb above row 524, stack show read-only + zero drift, Real 325".to_owned(),
        world_id: "sim-scope-status-001".to_owned(),
        seed: 60,
        steps: vec![
            Step::new("scope-status", f(&["scope", "status", "--json"]), status),
            Step::new("crate-contract-fdcare-cli", f(&["crate", "contract", "fdcare-cli", "--json"]), contract("fdcare-cli")),
            Step::new("crate-contract-fdcare-core", f(&["crate", "contract", "fdcare-core", "--json"]), contract("fdcare-core")),
            Step::new("crate-contract-unlisted-524", f(&["crate", "contract", "fdcare-mcp", "--json"]), refuse_524()),
            Step::new("planted-verb-above-row-524", f(&["mandate", "show", "--json"]), refuse_524()),
            Step::new("stack-show-read-only", f(&["stack", "show", "--json"]), stack),
            Step::new(
                "stack-drift-after-show",
                vec!["xtask".to_owned(), "stack".to_owned(), "drift".to_owned()],
                Expect::ok(),
            ),
            Step::new("real-world-325", f(&["--world", "real-prod-001", "scope", "status", "--json"]), real),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Built-in e2e script `orientation-m0` (`BD-056`, `GATE-ENV-DC-01`): the four orientation
/// verbs on an unbound shell. `triage` (and bare `fdcare`) returns five tiers in order, every
/// source empty with a reason and a degraded exit 4; `--focus` and `--actionable` drop sources and
/// keep the order; `next` proposes read-only moves, first `world list`, and no reserved act;
/// `capabilities` lists the section-28.5 limits, no mandate and the twelve false claim flags;
/// `doctor` reports all twelve components with exit 4; an unknown component and an unknown focus
/// refuse 346; a domain verb refuses 345 with fix `world list`; a verb above the allowlist row
/// refuses 524; and the envelope goldens still check.
#[must_use]
pub fn orientation_m0_e2e_script() -> Script {
    let f = |args: &[&str]| -> Vec<String> {
        std::iter::once("fdcare")
            .chain(args.iter().copied())
            .map(str::to_owned)
            .collect()
    };
    let expect = |exit: i32, paths: &[(&str, JsonValue)]| -> Expect {
        paths
            .iter()
            .try_fold(Expect::ok().with_exit(exit), |e, (ptr, v)| {
                e.with_json_path(ptr, v.clone())
            })
            .expect("orientation-m0 expectation")
    };
    let refuse = |code: u16, exit: i32, paths: &[(&str, JsonValue)]| -> Expect {
        let mut all = vec![
            ("/exit", JsonValue::Int(exit.into())),
            (
                "/refusal/code",
                JsonValue::str(format!("FDCARE-REF-{code:03}")),
            ),
        ];
        all.extend(paths.iter().cloned());
        let e = expect(exit, &all);
        e.with_refusal(RefusalCode::from_u16(code))
    };
    let s = JsonValue::str;
    let tiers = |verb: &'static str| -> Vec<(&'static str, JsonValue)> {
        vec![
            ("/verb", s(verb)),
            ("/status", s("degraded")),
            ("/exit", JsonValue::Int(4)),
            ("/data/context/world", s("unbound")),
            ("/data/context/data_hash", JsonValue::Null),
            ("/data/context/milestone", s("M0")),
            ("/data/next_actions/0/name", s("custody")),
            ("/data/next_actions/1/name", s("statutory_money_clocks")),
            ("/data/next_actions/2/name", s("records")),
            ("/data/next_actions/3/name", s("packets")),
            ("/data/next_actions/4/name", s("other")),
            ("/data/next_actions/0/items_count", s("0")),
            ("/data/next_actions/0/sources/0/id", s("custody_unknown")),
            ("/data/next_actions/0/sources/0/state", s("unavailable")),
            ("/data/next_actions/4/sources/5/id", s("due_forecasts")),
            ("/data/next_actions/4/sources/5/state", s("unavailable")),
            ("/data/health/law_pack/state", s("unverified_editions")),
            ("/data/health/authd/state", s("not_admitted")),
            ("/data/health/fa_bridge/state", s("not_admitted")),
            ("/data/health/mirrors/state", s("unobservable")),
            ("/next_actions/0/command/verb", s("world list")),
        ]
    };
    let components = [
        "sealer",
        "separation",
        "authd",
        "fa_bridge",
        "mcp_sidecar",
        "mirrors",
        "pins",
        "registries",
        "law_pack",
        "edrs",
        "clock_anchor",
        "substrate",
    ];
    let pointers: Vec<String> = (0..components.len())
        .map(|i| format!("/data/doctor/components/{i}/component"))
        .collect();
    let mut doctor: Vec<(&str, JsonValue)> = vec![
        ("/verb", s("doctor")),
        ("/status", s("degraded")),
        ("/data/doctor/overall", s("unhealthy")),
        ("/data/doctor/components/2/state", s("not_admitted")),
        ("/data/doctor/components/8/state", s("unverified_editions")),
        ("/data/doctor/components/10/state", s("fixed_epoch")),
        ("/anchor/as_of", s("2026-11-30T00:00:00Z")),
    ];
    for (ptr, name) in pointers.iter().zip(components) {
        doctor.push((ptr.as_str(), s(name)));
    }
    Script {
        name: "orientation-m0".to_owned(),
        description: "BD-056 orientation: triage/bare fdcare five tiers (exit 4, empty sources with reasons), --focus/--actionable keep order, next read-only (world list first, 0 reserved acts), capabilities limits/mandate null/12 false flags, doctor 12 components exit 4, unknown component/focus 346, unbound domain verb 345 -> world list, above-row verb 524, check-envelopes".to_owned(),
        world_id: "sim-orientation-m0-001".to_owned(),
        seed: 56,
        steps: vec![
            Step::new("triage-unbound", f(&["triage", "--json"]), expect(4, &tiers("triage"))),
            Step::new("bare-fdcare-is-triage", f(&["--json"]), expect(4, &tiers("triage"))),
            Step::new(
                "triage-focus-gym",
                f(&["triage", "--focus", "gym", "--json"]),
                expect(4, &[
                    ("/data/context/focus", s("gym")),
                    ("/data/next_actions/4/name", s("other")),
                    ("/data/next_actions/4/sources/0/id", s("due_forecasts")),
                    ("/data/omitted_sources/0/id", s("custody_unknown")),
                    ("/data/omitted_sources/0/reason", s("outside --focus gym")),
                ]),
            ),
            Step::new(
                "triage-actionable",
                f(&["triage", "--actionable", "--json"]),
                expect(4, &[
                    ("/data/context/actionable", JsonValue::Bool(true)),
                    ("/data/next_actions/3/name", s("packets")),
                    ("/data/next_actions/3/items_count", s("0")),
                    ("/data/omitted_sources/0/id", s("packets_not_ready")),
                    ("/data/omitted_sources/0/reason", s("human-gated (--actionable)")),
                ]),
            ),
            Step::new(
                "next-unbound",
                f(&["next", "--json"]),
                expect(4, &[
                    ("/verb", s("next")),
                    ("/data/next/count", s("5")),
                    ("/data/next/moves/0/verb", s("world list")),
                    ("/data/next/moves/0/kind", s("read")),
                    ("/data/next/reserved_acts_proposed", s("0")),
                    ("/next_actions/0/command/verb", s("world list")),
                ]),
            ),
            Step::new(
                "next-count-1",
                f(&["next", "--count", "1", "--json"]),
                expect(4, &[("/data/next/count", s("1")), ("/data/next/moves/0/rank", s("1"))]),
            ),
            Step::new(
                "capabilities-unbound",
                f(&["capabilities", "--json"]),
                expect(0, &[
                    ("/verb", s("capabilities")),
                    ("/data/capabilities/world", s("unbound")),
                    ("/data/capabilities/allowlist_row", s("allow-M0")),
                    ("/data/capabilities/mandate", JsonValue::Null),
                    ("/data/capabilities/flags/execution_authorized", JsonValue::Bool(false)),
                    ("/data/capabilities/flags/financial_statement_claim", JsonValue::Bool(false)),
                    ("/data/capabilities/limits/envelope_bytes", s("32768")),
                    ("/data/capabilities/limits/default_page", s("50")),
                    ("/data/capabilities/limits/max_page", s("1000")),
                    ("/data/capabilities/limits/max_wait_seconds", s("30")),
                    ("/data/capabilities/limits/max_default_mcp_tools", s("40")),
                    ("/data/capabilities/versions/fmt_env_1", s("1.0")),
                ]),
            ),
            Step::new(
                "capabilities-first-verb",
                f(&["capabilities", "--limit", "1", "--json"]),
                expect(0, &[
                    ("/data/capabilities/limits/max_page", s("1000")),
                    ("/page/limit", JsonValue::Int(1)),
                    ("/page/truncated", JsonValue::Bool(true)),
                ]),
            ),
            Step::new(
                "why-346",
                f(&["why", "346", "--json"]),
                expect(0, &[("/verb", s("why")), ("/data/why/id", s("FDCARE-REF-346"))]),
            ),
            Step::new(
                "why-340",
                f(&["why", "340", "--json"]),
                expect(0, &[
                    ("/data/why/id", s("FDCARE-REF-340")),
                    ("/data/why/name", s("ReservedActByAgent")),
                ]),
            ),
            Step::new(
                "robot-docs-guide",
                f(&["robot-docs", "guide", "--json"]),
                expect(0, &[("/verb", s("robot-docs")), ("/data/robot_docs/topic", s("guide"))]),
            ),
            Step::new(
                "robot-docs-refusals",
                f(&["robot-docs", "refusals", "--limit", "5", "--json"]),
                expect(0, &[
                    ("/data/robot_docs/topic", s("refusals")),
                    ("/page/limit", JsonValue::Int(5)),
                ]),
            ),
            Step::new(
                "completions-bash",
                f(&["completions", "bash", "--json"]),
                expect(0, &[("/verb", s("completions")), ("/data/completions/shell", s("bash"))]),
            ),
            Step::new(
                "completions-zsh",
                f(&["completions", "zsh", "--json"]),
                expect(0, &[("/data/completions/shell", s("zsh"))]),
            ),
            Step::new("doctor-twelve-components", f(&["doctor", "--json"]), expect(4, &doctor)),
            Step::new(
                "doctor-component-mirrors",
                f(&["doctor", "--component", "mirrors", "--json"]),
                expect(4, &[
                    ("/data/doctor/component/component", s("mirrors")),
                    ("/data/doctor/component/status", s("degraded")),
                    ("/data/doctor/component/state", s("unobservable")),
                ]),
            ),
            Step::new(
                "doctor-unknown-component-346",
                f(&["doctor", "--component", "sealr", "--json"]),
                refuse(346, 2, &[
                    ("/refusal/fix_cmd/verb", s("doctor")),
                    ("/refusal/fix_cmd/argv/1", s("sealer")),
                ]),
            ),
            Step::new(
                "triage-unknown-focus-346",
                f(&["triage", "--focus", "custdy", "--json"]),
                refuse(346, 2, &[("/refusal/fix_cmd/argv/1", s("custody"))]),
            ),
            Step::new(
                "domain-verb-unbound-345",
                f(&["tape", "status", "--json"]),
                refuse(345, 2, &[("/refusal/fix_cmd/verb", s("world list"))]),
            ),
            Step::new(
                "verb-above-row-524",
                f(&["gym", "status", "--json"]),
                refuse(524, 8, &[("/refusal/fix_hint", s("wait, or draft an amendment"))]),
            ),
            Step::new(
                "check-envelopes",
                vec!["xtask".to_owned(), "check-envelopes".to_owned()],
                Expect::ok(),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Built-in e2e script `m0-reads-core` (`BD-058`, plan §12.6, `GATE-ENV-DC-01`).
///
/// `fdcare-lab` provisions a Sim partition with the real week-1 tape and three stored replay
/// certificates (over the tape, over the claims as well, and the first with one certified-output
/// bit flipped). The real `fdcare` binary then
/// runs `ledger verify`, `cas get|verify`, `cert show` and `replay` (match twice, then 236 for the
/// altered certificate), refuses `ledger anchor` for the agent (524: an operator-kind verb whose
/// row stays `proposed` at M0), and answers an unknown cell,
/// flag, digest and certificate with 346 and the nearest match. The head envelope and every
/// partition byte are unchanged afterwards, and every envelope passes `check-envelopes`. The
/// reference reads of `xtask::m0_reads_ref` run before the head and partition checks.
#[must_use]
pub fn m0_reads_core_e2e_script() -> Script {
    let step = |name: &str, phase: &str, expect: Expect| {
        Step::new(
            name,
            vec!["xtask".into(), "m0-reads-fixture".into(), phase.into()],
            expect,
        )
    };
    let expect = |exit: i32, paths: &[(&str, JsonValue)]| -> Expect {
        paths
            .iter()
            .try_fold(Expect::ok().with_exit(exit), |e, (ptr, v)| {
                e.with_json_path(ptr, v.clone())
            })
            .expect("m0-reads-core expectation")
    };
    let refuse = |code: u16, exit: i32, paths: &[(&str, JsonValue)]| -> Expect {
        let mut all = vec![
            ("/exit", JsonValue::Int(exit.into())),
            (
                "/refusal/code",
                JsonValue::str(format!("FDCARE-REF-{code:03}")),
            ),
        ];
        all.extend(paths.iter().cloned());
        expect(exit, &all).with_refusal(RefusalCode::from_u16(code))
    };
    let s = JsonValue::str;
    let t = JsonValue::Bool(true);
    let kernels = "kernel-ledger-custody-proj+kernel-ledger-forecast-proj+kernel-ledger-ops-proj";
    let mut script = Script {
        name: "m0-reads-core".to_owned(),
        description: "BD-058 ledger reads on a provisioned Sim partition: ledger verify (all and --cell), cas get (bytes fenced untrusted) and cas verify, cert show, replay match, replay of a certificate with an altered output 236, ledger anchor refused for agents 524, unknown cell/flag/digest/certificate 346 with nearest match; refclass list, units cards and dialect show, calendar show (mmwr, source, site), clock explain both readings and a spring-gap 109, verify of a fresh evidence bundle and a one-byte tamper 235, unknown card/source/site/rule/bundle 346; head and partition bytes unchanged, check-envelopes".to_owned(),
        world_id: "sim-m0-reads-core-001".to_owned(),
        seed: 58,
        steps: vec![
            step(
                "seed-partition",
                "seed",
                expect(0, &[
                    ("/ok", t.clone()),
                    ("/provenance", s("Sim")),
                    ("/world", s("sim:W-reads")),
                    ("/certificates", JsonValue::Int(3)),
                ]),
            ),
            step(
                "head-baseline",
                "head-baseline",
                expect(0, &[
                    ("/verb", s("ledger head")),
                    ("/anchor/heads/0/cell", s("CELL-CLAIM")),
                    ("/anchor/heads/1/cell", s("CELL-TAPE")),
                    // Every provisioned cell, the empty one too, as `ledger verify` lists them.
                    ("/data/cells/0", s("CELL-CASE")),
                    ("/data/cells/1", s("CELL-CLAIM")),
                    ("/data/cells/2", s("CELL-TAPE")),
                    ("/data/empty_cells/0", s("CELL-CASE")),
                ]),
            ),
            step(
                "ledger-verify",
                "verify",
                expect(0, &[
                    ("/verb", s("ledger verify")),
                    ("/data/verified", t.clone()),
                    ("/data/cells/0/cell", s("CELL-CASE")),
                    ("/data/cells/0/head_seq", JsonValue::Null),
                    ("/data/cells/1/cell", s("CELL-CLAIM")),
                    ("/data/cells/1/uncommitted_tail_bytes", s("0")),
                    ("/data/cells/2/cell", s("CELL-TAPE")),
                    ("/data/cells/2/uncommitted_tail_bytes", s("0")),
                    ("/data/empty_cells/0", s("CELL-CASE")),
                ]),
            ),
            step(
                "ledger-verify-cell",
                "verify-cell",
                expect(0, &[("/data/cells/0/cell", s("CELL-TAPE"))]),
            ),
            step(
                "head-one-cell",
                "head-cell",
                expect(0, &[
                    ("/verb", s("ledger head")),
                    ("/data/cells", JsonValue::Array(vec![s("CELL-TAPE")])),
                    // The anchor still binds every cell of the partition.
                    ("/anchor/heads/0/cell", s("CELL-CLAIM")),
                ]),
            ),
            step(
                "unknown-cell-346",
                "verify-unknown-cell",
                refuse(346, 2, &[
                    ("/refusal/fix_cmd/verb", s("ledger verify")),
                    ("/refusal/fix_cmd/argv/1", s("CELL-TAPE")),
                    ("/data/nearest", s("CELL-TAPE")),
                ]),
            ),
            step(
                "unknown-flag-346",
                "unknown-flag",
                refuse(346, 2, &[("/refusal/fix_cmd/verb", s("cas verify"))]),
            ),
            step(
                "cas-get",
                "cas-get",
                expect(0, &[
                    ("/verb", s("cas get")),
                    ("/data/verified", t.clone()),
                    ("/data/content_truncated", JsonValue::Bool(false)),
                ]),
            ),
            step(
                "cas-verify",
                "cas-verify",
                expect(0, &[("/verb", s("cas verify")), ("/data/verified", t.clone())]),
            ),
            step(
                "cas-get-certificate",
                "cas-get-certificate",
                expect(0, &[("/verb", s("cas get")), ("/data/verified", t.clone())]),
            ),
            step(
                "cas-verify-certificate",
                "cas-verify-certificate",
                expect(0, &[("/verb", s("cas verify")), ("/data/verified", t.clone())]),
            ),
            step(
                "unknown-digest-346",
                "cas-unknown",
                refuse(346, 2, &[("/refusal/fix_cmd/verb", s("cas get"))]),
            ),
            step(
                "cert-show",
                "cert-show",
                expect(0, &[
                    ("/verb", s("cert show")),
                    ("/data/class", s("Exact")),
                    ("/data/kernels/2/id", s("kernel-ledger-ops-proj")),
                    ("/next_actions/0/command/verb", s("replay")),
                ]),
            ),
            // The altered certificate is still a stored one; only replay can tell that it is wrong.
            step(
                "cert-show-altered",
                "cert-show-altered",
                expect(0, &[
                    ("/verb", s("cert show")),
                    ("/data/class", s("Exact")),
                    ("/next_actions/0/command/verb", s("replay")),
                ]),
            ),
            step(
                "not-a-certificate-346",
                "cert-not-certificate",
                refuse(346, 2, &[("/refusal/fix_cmd/verb", s("cert show"))]),
            ),
            step(
                "replay-match",
                "replay-good",
                expect(0, &[
                    ("/verb", s("replay")),
                    ("/data/result", s("match")),
                    ("/data/class", s("Exact")),
                    ("/data/anchor_is_current", t.clone()),
                ]),
            ),
            // Certified over the claims as well as the tape they were made from.
            step(
                "replay-whole-ledger",
                "replay-whole",
                expect(0, &[
                    ("/verb", s("replay")),
                    ("/data/result", s("match")),
                    ("/data/anchor_is_current", t.clone()),
                    ("/anchor/heads/0/cell", s("CELL-CLAIM")),
                    ("/anchor/heads/1/cell", s("CELL-TAPE")),
                ]),
            ),
            step(
                "replay-tampered-236",
                "replay-tampered",
                refuse(236, 8, &[
                    ("/data/replay/result", s("diverged")),
                    ("/data/replay/kernels", s(kernels)),
                    ("/data/replay/class", s("Exact")),
                    ("/refusal/fix_cmd/verb", s("cert show")),
                ]),
            ),
            step(
                "ledger-anchor-agent-524",
                "anchor",
                refuse(524, 8, &[("/verb", s("ledger anchor"))]),
            ),
            step(
                "rules-show-synthetic",
                "rules-show",
                expect(0, &[
                    ("/verb", s("rules show")),
                    ("/data/rules/edition", s("US-TX-PRENEED-2026-SYNTH")),
                    ("/data/rules/verification", s("Synthetic")),
                    ("/data/rules/world_admission", s("Admitted")),
                    ("/flags/execution_authorized", JsonValue::Bool(false)),
                ]),
            ),
            step(
                "rules-show-waiting",
                "rules-show-waiting",
                expect(0, &[
                    ("/data/rules/edition", s("US-TX-WAITING-2026-SYNTH")),
                    ("/data/rules/topic", s("waiting")),
                    ("/data/rules/verification", s("Synthetic")),
                ]),
            ),
            step(
                "rules-coverage-preserves-gaps",
                "rules-coverage",
                expect(4, &[
                    ("/verb", s("rules coverage")),
                    // The persisted registry expands 41 act IDs into 50 jurisdiction/basis rows.
                    ("/data/rules/reserved_act_count", s("50")),
                    ("/flags/regulatory_compliance_claim", JsonValue::Bool(false)),
                ]),
            ),
            step(
                "rules-coverage-elsewhere",
                "rules-coverage-elsewhere",
                expect(4, &[
                    ("/data/rules/jurisdiction", s("US-OK")),
                    ("/data/rules/aspect_count", s("1")),
                    ("/data/rules/gaps/0", s("JurisdictionUnsupported")),
                ]),
            ),
            step(
                "rules-kat-08-exact",
                "rules-evaluate-08",
                expect(0, &[
                    ("/data/rules/status", s("Computed")),
                    ("/data/rules/verification", s("Synthetic")),
                    ("/data/rules/totals/refund/minor", s("930000")),
                    ("/data/rules/totals/refund/unit", s("USD-cent")),
                    ("/flags/trust_funding_claim", JsonValue::Bool(false)),
                ]),
            ),
            step(
                "rules-kat-09-exact",
                "rules-evaluate-09",
                expect(0, &[
                    ("/data/rules/status", s("Computed")),
                    ("/data/rules/totals/refund/minor", s("180000")),
                    ("/data/rules/totals/first_year_floor/minor", s("180000")),
                    ("/flags/execution_authorized", JsonValue::Bool(false)),
                ]),
            ),
            step("rules-stale-114", "rules-stale", refuse(114, 6, &[])),
            step("rules-unknown-topic-346", "rules-unknown-topic", refuse(346, 2, &[])),
            step("rules-wrong-input-schema-346", "rules-invalid-input", refuse(346, 2, &[])),
            step(
                "head-unchanged",
                "head-after",
                expect(0, &[("/verb", s("ledger head"))]),
            ),
            step(
                "audit-no-writes",
                "audit",
                expect(0, &[
                    ("/partition_unchanged", t.clone()),
                    ("/replay_match_traced", t.clone()),
                    ("/replay_divergence_traced", t.clone()),
                    ("/anchor_refusal_traced", t),
                ])
                .with_evidence(PathPat::Exact(crate::m0_reads::TRACE_LOG.to_owned())),
            ),
            Step::new(
                "check-envelopes",
                vec!["xtask".to_owned(), "check-envelopes".to_owned()],
                Expect::ok(),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    };
    // BD-058 reference reads (`xtask::m0_reads_ref`) run before the head and partition checks.
    let at = script
        .steps
        .iter()
        .position(|step| step.name == "head-unchanged")
        .expect("m0-reads-core has a head-unchanged step");
    script.steps.splice(at..at, crate::m0_reads_ref::steps());
    crate::m0_reads_claims::splice_claim_steps(&mut script);
    crate::m0_reads_claims::splice_units_steps(&mut script);
    script
}

/// Built-in e2e script `tape-register` (`BD-033`, `GATE-TAPE-01 (a), (d), (e)`):
///
/// Exercises forecast registration on a Sim lane, week-1 seven-lane tape manifest (`(a)`),
/// paused StatCan `13-10-0768` rendering `Stale` exit `4` (`(d)`), synthetic release advancement
/// and first-capture resolution, zero eligible registrations after/overlapping cutoff (`(e)`),
/// bit-identical `CELL-FCST` + `CELL-TAPE` ledger replay, and negative defect checks.
#[must_use]
pub fn tape_register_e2e_script() -> Script {
    let mut steps = Vec::new();

    let cycle_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/week1_lanes", JsonValue::Int(7)))
        .and_then(|e| e.with_json_path("/statcan_state", JsonValue::str("Stale")))
        .and_then(|e| e.with_json_path("/statcan_read_exit", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/eligible_after_cutoff", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/replay_bit_identical", JsonValue::Bool(true)))
        .expect("tape-register cycle expectation");
    steps.push(Step::new(
        "cycle-register-resolve-replay",
        vec![
            "xtask".to_owned(),
            "tape-register".to_owned(),
            "--json".to_owned(),
        ],
        cycle_expect,
    ));

    let statcan_expect = Expect::ok()
        .with_exit(4)
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/lane", JsonValue::str("statcan-13-10-0768")))
        .and_then(|e| e.with_json_path("/state", JsonValue::str("Stale")))
        .and_then(|e| e.with_json_path("/read_exit_code", JsonValue::Int(4)))
        .expect("statcan status stale expectation");
    steps.push(Step::new(
        "tape-status-statcan-stale",
        vec![
            "xtask".to_owned(),
            "tape-register".to_owned(),
            "--case".to_owned(),
            "status-statcan".to_owned(),
            "--json".to_owned(),
        ],
        statcan_expect,
    ));

    let negative_cases: &[(&str, u16, i32)] = &[
        ("backdate-tape", 230, 6),
        ("overwrite-tape", 230, 6),
        ("edit-forecast", 230, 6),
        ("late-registration", 221, 3),
        ("non-first-snapshot", 234, 6),
        ("stale-lane-score", 234, 6),
        ("pooled-authors", 226, 3),
        ("log-min-mass", 228, 3),
        ("invalid-null-contract", 247, 3),
        ("forged-assessment", 238, 8),
    ];

    for &(case_name, code, exit) in negative_cases {
        let neg_expect = Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code))
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|e| e.with_json_path("/case", JsonValue::str(case_name)))
            .expect("tape-register negative expectation");
        steps.push(Step::new(
            format!("negative-{case_name}"),
            vec![
                "xtask".to_owned(),
                "tape-register".to_owned(),
                "--case".to_owned(),
                case_name.to_owned(),
                "--json".to_owned(),
            ],
            neg_expect,
        ));
    }

    Script {
        name: "tape-register".to_owned(),
        description:
            "BD-033 GATE-TAPE-01 (a)(d)(e): seven-lane week-1 tape, paused StatCan Stale status, forecast register/resolve, bit-identical ledger replay, and negative checks"
                .to_owned(),
        world_id: "sim-tape-001".to_owned(),
        seed: 33,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Canonical `e2e:anchor` acceptance script (`BD-032`, `GATE-ANCHOR-01`, plan §12.4–§12.6).
///
/// Exercises:
/// - Real BD-031 `snapshot_anchor` pushed to an isolated local bare-repo stand-in with an
///   independent receipt-time shim (explicitly labeled `SimWitness`);
/// - The four required descriptive fixtures (`early-release`, `delayed-pull`, `tampered-token`,
///   `overlapping-interval`), verifying none is ever eligible;
/// - `host-date-only` (`239`) and planted negatives (`tampered-receipt` `239`, `stale-anchor`
///   `233` both live-head & HWW, `wrong-head` `235`);
/// - Real `fdcare doctor --component anchor` checks (read-only local bare repo passes `0`;
///   agent-writable local bare repo refuses `239` exit `8`);
/// - Complete `GATE-ANCHOR-01` audit including planted 1-late-forced-eligible failure check.
#[must_use]
pub fn anchor_e2e_script() -> Script {
    let mut steps = Vec::new();

    // 1. Eligible non-Sim push bound to real BD-031 anchor heads (SimWitness stand-in).
    let elig_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/eligible", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/witness_mode", JsonValue::str("SimWitness")))
        .and_then(|e| e.with_json_path("/accepted_lo_us", JsonValue::Int(4_000_000)))
        .and_then(|e| e.with_json_path("/accepted_hi_us", JsonValue::Int(4_500_000)))
        .and_then(|e| e.with_json_path("/cutoff_lower_us", JsonValue::Int(5_000_000)))
        .expect("anchor eligible-push expectation");
    steps.push(Step::new(
        "anchor-eligible-push",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "eligible-push".to_owned(),
        ],
        elig_expect,
    ));

    // 2. Fixture: early-release -> Descriptive (225, exit 3).
    let early_expect = Expect::ok()
        .with_exit(3)
        .with_refusal(RefusalCode::from_u16(225))
        .with_json_path("/eligible", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/descriptive_reason", JsonValue::str("early_release")))
        .and_then(|e| e.with_json_path("/accepted_hi_us", JsonValue::Int(4_500_000)))
        .and_then(|e| e.with_json_path("/cutoff_lower_us", JsonValue::Int(4_200_000)))
        .expect("anchor early-release expectation");
    steps.push(Step::new(
        "fixture-early-release",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "early-release".to_owned(),
        ],
        early_expect,
    ));

    // 3. Fixture: delayed-pull -> Descriptive (225, exit 3).
    let delayed_expect = Expect::ok()
        .with_exit(3)
        .with_refusal(RefusalCode::from_u16(225))
        .with_json_path("/eligible", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/descriptive_reason", JsonValue::str("delayed_pull")))
        .and_then(|e| e.with_json_path("/accepted_lo_us", JsonValue::Int(5_100_000)))
        .and_then(|e| e.with_json_path("/cutoff_lower_us", JsonValue::Int(5_000_000)))
        .expect("anchor delayed-pull expectation");
    steps.push(Step::new(
        "fixture-delayed-pull",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "delayed-pull".to_owned(),
        ],
        delayed_expect,
    ));

    // 4. Fixture: tampered-token -> WitnessInvalid (239, exit 8), never eligible.
    let tampered_tok_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(239))
        .with_json_path("/eligible", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/descriptive_reason", JsonValue::str("witness_invalid")))
        .expect("anchor tampered-token expectation");
    steps.push(Step::new(
        "fixture-tampered-token",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "tampered-token".to_owned(),
        ],
        tampered_tok_expect,
    ));

    // 5. Fixture: overlapping-interval -> Descriptive (225, exit 3).
    let overlap_expect = Expect::ok()
        .with_exit(3)
        .with_refusal(RefusalCode::from_u16(225))
        .with_json_path("/eligible", JsonValue::Bool(false))
        .and_then(|e| {
            e.with_json_path(
                "/descriptive_reason",
                JsonValue::str("overlapping_interval"),
            )
        })
        .and_then(|e| e.with_json_path("/accepted_lo_us", JsonValue::Int(4_500_000)))
        .and_then(|e| e.with_json_path("/accepted_hi_us", JsonValue::Int(5_500_000)))
        .and_then(|e| e.with_json_path("/cutoff_lower_us", JsonValue::Int(5_000_000)))
        .expect("anchor overlapping-interval expectation");
    steps.push(Step::new(
        "fixture-overlapping-interval",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "overlapping-interval".to_owned(),
        ],
        overlap_expect,
    ));

    // 6. Planted negative: host-date-only receipt refused (239, exit 8).
    let host_date_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(239))
        .with_json_path("/eligible", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/descriptive_reason", JsonValue::str("witness_invalid")))
        .expect("anchor host-date-only expectation");
    steps.push(Step::new(
        "planted-host-date-only",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "host-date-only".to_owned(),
        ],
        host_date_expect,
    ));

    // 7. Planted negative: tampered receipt fields refused (239, exit 8).
    let tampered_rec_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(239))
        .with_json_path("/eligible", JsonValue::Bool(false))
        .expect("anchor tampered-receipt expectation");
    steps.push(Step::new(
        "planted-tampered-receipt",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "tampered-receipt".to_owned(),
        ],
        tampered_rec_expect,
    ));

    // 8. Planted negative: stale anchor (advanced live BD-031 head & HWW) refused (233, exit 6).
    let stale_expect = Expect::ok()
        .with_exit(6)
        .with_refusal(RefusalCode::from_u16(233))
        .with_json_path("/eligible", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/hww_refusal_code", JsonValue::str("FDCARE-REF-233")))
        .expect("anchor stale-anchor expectation");
    steps.push(Step::new(
        "planted-stale-anchor",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "stale-anchor".to_owned(),
        ],
        stale_expect,
    ));

    // 9. Planted negative: wrong head digest against live BD-031 ledger refused (235, exit 8).
    let wrong_head_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(235))
        .with_json_path("/eligible", JsonValue::Bool(false))
        .expect("anchor wrong-head expectation");
    steps.push(Step::new(
        "planted-wrong-head",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "wrong-head".to_owned(),
        ],
        wrong_head_expect,
    ));

    // 10. Real `fdcare doctor --component anchor`: read-only local bare repo passes (exit 0).
    let doc_clean_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/component", JsonValue::str("anchor")))
        .and_then(|e| e.with_json_path("/agent_has_write_credential", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/remote_writable", JsonValue::Bool(false)))
        .expect("doctor-clean expectation");
    steps.push(Step::new(
        "doctor-anchor-clean",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "doctor-clean".to_owned(),
        ],
        doc_clean_expect,
    ));

    // 11. Real `fdcare doctor --component anchor`: agent-writable local bare repo refuses 239 (exit 8).
    let doc_rw_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(239))
        .with_json_path("/component", JsonValue::str("anchor"))
        .and_then(|e| e.with_json_path("/agent_writable_detected", JsonValue::Bool(true)))
        .expect("doctor-writable expectation");
    steps.push(Step::new(
        "doctor-anchor-writable-refused-239",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "doctor-writable".to_owned(),
        ],
        doc_rw_expect,
    ));

    // 12. Full GATE-ANCHOR-01 audit including planted 1-late-forced-eligible failure check.
    let gate_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-ANCHOR-01")))
        .and_then(|e| e.with_json_path("/outcome", JsonValue::str("Passed")))
        .and_then(|e| e.with_json_path("/witness_mode", JsonValue::str("SimWitness")))
        .and_then(|e| e.with_json_path("/eligible_batches", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/descriptive_225_batches", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/invalid_239_batches", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/violations", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/planted_one_late_fails_gate", JsonValue::Bool(true)))
        .expect("gate-audit expectation");
    steps.push(Step::new(
        "gate-anchor-01-audit",
        vec![
            "xtask".to_owned(),
            "anchor".to_owned(),
            "e2e-fixture".to_owned(),
            "gate-audit".to_owned(),
        ],
        gate_expect,
    ));

    Script {
        name: "anchor".to_owned(),
        description:
            "BD-032 GATE-ANCHOR-01: real BD-031 anchor push to local bare stand-in (SimWitness), four descriptive fixtures, tampered/stale/wrong-head planted negatives, and fdcare doctor --component anchor"
                .to_owned(),
        world_id: "sim-anchor-001".to_owned(),
        seed: 32,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Built-in e2e script `scalar-goldens` (`BD-220`, `GATE-SCALAR-01`, `FMT-SCALAR-1`, `OPEN-DET-2`):
///
/// Exercises the live host `FMT-SCALAR-1` cross-decoder corpus, verifies real two-ISA golden
/// equality (`aarch64-darwin` + `x86_64-linux` -> `BitwisePortable`), checks 1-ISA `OPEN-DET-2`
/// selection (`DeterministicPerIsa` while other clauses still block), runs bounded-allocation
/// Philox fuzzing and `nan_bound_never_reaches_met`, and triggers all 9 negative `248` refusal
/// paths (exit `3`).
#[must_use]
pub fn scalar_goldens_e2e_script() -> Script {
    let mut steps = Vec::new();

    let full_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/live_matches_own_golden", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/two_isa_equal", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/one_isa_selected", JsonValue::str("DeterministicPerIsa")))
        .and_then(|e| e.with_json_path("/two_isa_selected", JsonValue::str("BitwisePortable")))
        .and_then(|e| e.with_json_path("/nan_bound_safe", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/fuzz_cap_breaches", JsonValue::Int(0)))
        .expect("check-scalar full expectation");
    steps.push(Step::new(
        "scalar-gate-two-isa-and-fuzz",
        vec![
            "xtask".to_owned(),
            "check-scalar".to_owned(),
            "--json".to_owned(),
        ],
        full_expect,
    ));

    let one_isa_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/listed_isas", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/cross_isa_absent_recorded", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/selected_class", JsonValue::str("DeterministicPerIsa")))
        .and_then(|e| e.with_json_path("/other_clauses_still_block", JsonValue::Bool(true)))
        .expect("check-scalar one-isa-config expectation");
    steps.push(Step::new(
        "scalar-open-det-2-single-isa",
        vec![
            "xtask".to_owned(),
            "check-scalar".to_owned(),
            "--case".to_owned(),
            "one-isa-config".to_owned(),
            "--json".to_owned(),
        ],
        one_isa_expect,
    ));

    let negative_cases: &[&str] = &[
        "nan-bound",
        "infinity",
        "neg-zero-strict",
        "unordered-quantiles",
        "improper-probs",
        "i128-overflow",
        "support-violation",
        "alloc-bomb",
        "cross-isa-divergence",
    ];
    for &case_name in negative_cases {
        let neg_expect = Expect::ok()
            .with_exit(3)
            .with_refusal(RefusalCode::from_u16(248))
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|e| e.with_json_path("/case", JsonValue::str(case_name)))
            .expect("check-scalar negative expectation");
        steps.push(Step::new(
            format!("negative-{case_name}"),
            vec![
                "xtask".to_owned(),
                "check-scalar".to_owned(),
                "--case".to_owned(),
                case_name.to_owned(),
                "--json".to_owned(),
            ],
            neg_expect,
        ));
    }

    Script {
        name: "scalar-goldens".to_owned(),
        description:
            "BD-220 GATE-SCALAR-01: FMT-SCALAR-1 two-ISA (aarch64-darwin + x86_64-linux) goldens, OPEN-DET-2 1-ISA mode, nan_bound_never_reaches_met, bounded-allocation fuzz, and refusal 248 negatives"
                .to_owned(),
        world_id: "sim-scalar-001".to_owned(),
        seed: 220,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Built-in BD-021 `e2e:check-features` script (`GATE-AS-RUN-01` feature-parity clause).
///
/// Runs `xtask check-features --json` on the live repository (asserting all three resolved
/// `asupersync` feature sets — production `fdcare`, lab harness `fdcare-lab`, and `cargo test`
/// across every workspace member — equal exactly `["process", "slim-runtime-profile"]` with
/// `default-features = false`, isolated `closures/ingest`, and zero `--all-features` hits),
/// then runs all 6 planted-divergence checks on isolated manifest copies (`dev-dep-test-internals`,
/// `transitive-proc-macros`, `lab-extra-feature`, `prod-missing-process`, `all-features-script`,
/// `default-features-enabled`), asserting exit `8` and `FDCARE-REF-512` (`BannedDependency`) with
/// actionable fix text and per-profile diffs.
#[must_use]
pub fn check_features_e2e_script() -> Script {
    let expected_feats = JsonValue::Array(vec![
        JsonValue::str("process"),
        JsonValue::str("slim-runtime-profile"),
    ]);

    let clean_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-AS-RUN-01")))
        .and_then(|e| e.with_json_path("/clause", JsonValue::str("check-features")))
        .and_then(|e| e.with_json_path("/all_three_equal", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/default_features", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/profiles/production/features", expected_feats.clone()))
        .and_then(|e| e.with_json_path("/profiles/lab/features", expected_feats.clone()))
        .and_then(|e| e.with_json_path("/profiles/cargo_test/features", expected_feats))
        .and_then(|e| e.with_json_path("/ingest_closure_isolated", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/all_features_hits", JsonValue::Int(0)))
        .expect("check-features clean expectation");

    let mut steps = vec![Step::new(
        "live-repo-feature-parity",
        vec![
            "xtask".to_owned(),
            "check-features".to_owned(),
            "--json".to_owned(),
        ],
        clean_expect,
    )];

    for &case in crate::features::PLANTED_FEATURE_CASES {
        let planted_expect = Expect::ok()
            .with_exit(8)
            .with_refusal(RefusalCode::from_u16(512))
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-AS-RUN-01")))
            .and_then(|e| e.with_json_path("/planted", JsonValue::str(case)))
            .expect("check-features planted expectation");
        steps.push(Step::new(
            format!("planted-{case}"),
            vec![
                "xtask".to_owned(),
                "check-features".to_owned(),
                "--planted".to_owned(),
                case.to_owned(),
                "--json".to_owned(),
            ],
            planted_expect,
        ));
    }

    Script {
        name: "check-features".to_owned(),
        description: "BD-021 GATE-AS-RUN-01 feature parity: production == lab == cargo test (slim-runtime-profile + process) and 6 planted divergences -> 512".to_owned(),
        world_id: "sim-features-001".to_owned(),
        seed: 21,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

fn owner_verification_script() -> Script {
    let expect = Expect::ok()
        .with_json_path("/verification_scope", JsonValue::str("build-measurement"))
        .and_then(|e| e.with_json_path("/artifact_admission", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/binary_pin_verified", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/closure_receipt_verified", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/independent_receipts_verified", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/replayed", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/wrong_producer_exit", JsonValue::Int(8)))
        .and_then(|e| e.with_json_path("/wrong_producer_refusal", JsonValue::str("FDCARE-REF-514")))
        .expect("owner verification expectations")
        .with_evidence(PathPat::Exact(crate::airlock::AIRLOCKS_REGISTRY.into()))
        .with_evidence(PathPat::Exact("closures/ingest/Cargo.lock".into()));
    Script {
        name: "owner-verification".into(),
        description: "Two ingest targets and offline replay with matching and incorrect producers"
            .into(),
        world_id: "sim-owner-verification-001".into(),
        seed: 124,
        steps: vec![Step::new(
            "reproduce-and-replay-ingest",
            vec![
                "xtask".into(),
                "check-airlock".into(),
                "--measure".into(),
                "--alt-target".into(),
                "--verify-control".into(),
            ],
            expect,
        )],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

// Qualification runs only pass on an eligible worker. Keep the portable BD-225
// measurement script separate so "host-bound-not-compared" stays visible there.
fn ingest_readmission_script() -> Script {
    use crate::airlock::{AIRLOCKS_REGISTRY, INGEST_BIN, parse_airlock_rows_text};
    let compiled = parse_airlock_rows_text(include_str!("../../../registries/airlocks.toml"))
        .ok()
        .and_then(|rows| rows.into_iter().find(|r| r.bin == INGEST_BIN));
    // Never panic while listing scripts if a bad registry made it into the build.
    let pin = |key: fn(&crate::airlock::AirlockRow) -> &String| {
        JsonValue::str(compiled.as_ref().map(key).map_or("invalid-registry", String::as_str))
    };
    let lock = fdcare_core::ids::Digest32::blake3(include_bytes!("../../../closures/ingest/Cargo.lock"));
    let source = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/verification_scope", JsonValue::str("current-inputs")))
        .and_then(|e| e.with_json_path("/closure_digest", pin(|r| &r.closure)))
        .and_then(|e| e.with_json_path("/dependency_closure", JsonValue::str(lock.to_hex())))
        .and_then(|e| e.with_json_path("/binary_pin_verified", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/artifact_admission", JsonValue::Bool(false)))
        .expect("readmission input assertions")
        .with_evidence(PathPat::Exact(AIRLOCKS_REGISTRY.into()))
        .with_evidence(PathPat::Exact("closures/ingest/Cargo.lock".into()));
    let mut steps = vec![Step::new("ingest-inputs",
        vec!["xtask".into(), "check-airlock".into(), "--inputs-only".into()], source)];
    for (case, path) in [
        ("neg-514-core-changed", "crates/fdcare-core/src/lib.rs"),
        ("neg-514-closure-changed", "closures/ingest/src/main.rs"),
        ("neg-514-sibling", AIRLOCKS_REGISTRY),
    ] {
        let expect = Expect::ok().with_exit(8).with_refusal(RefusalCode::from_u16(514))
            .with_json_path("/control_passed", JsonValue::Bool(true))
            .and_then(|e| e.with_json_path("/checker", JsonValue::str("verify_row_digests")))
            .expect("input mutation assertions")
            .with_evidence(PathPat::Exact(path.into()));
        steps.push(Step::new(case, vec!["xtask".into(), "wp02-m0".into(), case.into()], expect));
    }
    for mut step in ingest_airlock_e2e_script().steps {
        match step.name.as_str() {
            "live-repo-ingest-airlock" => {
                step.expect = step.expect
                    .with_json_path("/binary_compare", JsonValue::str("matched"))
                    .and_then(|e| e.with_json_path("/binary_pin_verified", JsonValue::Bool(true)))
                    .and_then(|e| e.with_json_path("/binary_digest", pin(|r| &r.binary)))
                    .and_then(|e| e.with_json_path("/closure_digest", pin(|r| &r.closure)))
                    .and_then(|e| e.with_json_path("/control/crossing_producer", pin(|r| &r.producer)))
                    .and_then(|e| e.with_json_path("/artifact_admission", JsonValue::Bool(false)))
                    .expect("eligible host and crossing assertions");
            }
            "planted-binary-digest" | "planted-producer-digest" => {}
            _ => continue,
        }
        step.expect = step.expect.with_evidence(PathPat::Exact(AIRLOCKS_REGISTRY.into()));
        steps.push(step);
    }
    Script {
        name: "ingest-readmission".into(),
        description: "BD-225 eligible-host measurement, current source closure, binary and crossing".into(),
        world_id: "sim-ingest-readmission-001".into(),
        seed: 108,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Built-in BD-225 `e2e:ingest-airlock` script (`audit:ingest-airlock`, plan §29.7, §29.12).
///
/// Runs `xtask check-airlock --json` on the live repository (row digests recomputed, the admitted
/// binary built and digested, one real control call under the row's `ResourceBudget`), then each
/// planted negative: a second ingest bin without a row, a closure digest that is not
/// `data.producer`, a binary that is not the admitted one, and one overrun per budget limit
/// (stdout, schema, CPU, memory, deadline). Exit `8` with `514` or `524` and the exact fix text.
#[must_use]
pub fn ingest_airlock_e2e_script() -> Script {
    let clean_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("audit:ingest-airlock")))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-225")))
        .and_then(|e| e.with_json_path("/bin", JsonValue::str("fdcare-ingest")))
        .and_then(|e| e.with_json_path("/effect_class", JsonValue::str("Pure")))
        .and_then(|e| e.with_json_path("/control/exit", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/receipts/status", JsonValue::str("OPEN")))
        .expect("ingest-airlock clean expectation");

    let mut steps = vec![Step::new(
        "live-repo-ingest-airlock",
        vec![
            "xtask".to_owned(),
            "check-airlock".to_owned(),
            "--json".to_owned(),
            "--stable".to_owned(),
        ],
        clean_expect,
    )];

    for &case in crate::airlock::PLANTED_AIRLOCK_CASES {
        let (code, name, fix) =
            if matches!(case, "binary-digest" | "closure-digest" | "producer-digest") {
                (514, "AirlockDigestMismatch", "rebuild at the pin")
            } else {
                (524, "NotOnAllowlist", "wait, or draft an amendment")
            };
        let limit = match case {
            "binary-digest" => "binary",
            "closure-digest" => "closure",
            "producer-digest" => "producer",
            other => other,
        };
        let planted_expect = Expect::ok()
            .with_exit(8)
            .with_refusal(RefusalCode::from_u16(code))
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|e| e.with_json_path("/gate", JsonValue::str("audit:ingest-airlock")))
            .and_then(|e| e.with_json_path("/planted", JsonValue::str(case)))
            .and_then(|e| e.with_json_path("/refusal_name", JsonValue::str(name)))
            .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str(fix)))
            .and_then(|e| e.with_json_path("/limit", JsonValue::str(limit)))
            .expect("ingest-airlock planted expectation");
        steps.push(Step::new(
            format!("planted-{case}"),
            vec![
                "xtask".to_owned(),
                "check-airlock".to_owned(),
                "--planted".to_owned(),
                case.to_owned(),
            ],
            planted_expect,
        ));
    }

    Script {
        name: "ingest-airlock".to_owned(),
        description: "BD-225 audit:ingest-airlock: fdcare-ingest airlock row (closure, binary, effect class, ResourceBudget, crossing producer) and 9 planted negatives -> 514/524".to_owned(),
        world_id: "sim-ingest-airlock-001".to_owned(),
        seed: 225,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

// Bind the command to this build's inventory. Compare the complete pending
// list, including owner identity, as well as the number of checked decoders.
fn format_expectation(strict: bool) -> Expect {
    let Ok((digest, due)) = crate::formats::inventory::declared(include_str!("../../../registries/formats.toml")) else {
        // A malformed registry must not panic during discovery of unrelated scripts.
        return Expect::ok().with_json_path("/ok", JsonValue::Bool(true)).expect("valid pointer");
    };
    if strict && let Err(e) = due.strict() {
        return Expect::ok().with_exit(8)
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|v| v.with_json_path("/rule", JsonValue::str(e.rule)))
            .and_then(|v| v.with_json_path("/detail", JsonValue::str(e.detail)))
            .expect("strict failure pointers");
    }
    let pending = due.pending.iter().map(|(id, owner)| JsonValue::Object([
        ("id".into(), JsonValue::str(id.as_str())),
        ("owning_bead".into(), JsonValue::str(owner.as_str())),
    ].into_iter().collect())).collect();
    Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/command", JsonValue::str("freeze-formats")))
        .and_then(|e| e.with_json_path("/registry_digest", JsonValue::str(digest)))
        .and_then(|e| e.with_json_path("/total_formats", JsonValue::Int(63)))
        .and_then(|e| e.with_json_path("/frozen_binary_formats", JsonValue::Int(due.binary as i128)))
        .and_then(|e| e.with_json_path("/frozen_text_formats", JsonValue::Int(due.text as i128)))
        .and_then(|e| e.with_json_path("/binary_fuzz_targets_verified", JsonValue::Int(due.binary as i128)))
        .and_then(|e| e.with_json_path("/binary_fuzz_iterations_total", JsonValue::Int(200 * due.binary as i128)))
        .and_then(|e| e.with_json_path("/draft_later_formats", JsonValue::Int(32)))
        .and_then(|e| e.with_json_path("/pending_m0_count", JsonValue::Int(due.pending.len() as i128)))
        .and_then(|e| e.with_json_path("/pending_m0", JsonValue::Array(pending)))
        .and_then(|e| e.with_json_path("/scalar_fixtures_verified", JsonValue::Bool(true)))
        .expect("formats-freeze clean expectation")
}

fn format_exit_transition_script() -> Script {
    let mut steps = Vec::new();
    for (step, strict) in [("verified-decoders", false), ("strict-exit", true)] {
        let log = format!("target/test-logs/format-exit-{step}.jsonl");
        let mut argv = vec!["xtask".into(), "freeze-formats".into(), "--check".into(),
                            "--json".into(), "--log-file".into(), log.clone()];
        if strict {
            argv.push("--strict-no-pending".into());
        }
        let expect = format_expectation(strict)
            .with_evidence(PathPat::Exact("registries/formats.toml".into()))
            .with_evidence(PathPat::Exact(log));
        steps.push(Step::new(step, argv, expect));
    }
    for &(case, id, rule) in crate::formats::EXIT_DEFECTS {
        let expect = Expect::ok().with_exit(8)
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|e| e.with_json_path("/defect_case", JsonValue::str(case)))
            .and_then(|e| e.with_json_path("/format_id", JsonValue::str(id)))
            .and_then(|e| e.with_json_path("/rule", JsonValue::str(rule)))
            .expect("inventory defect pointers");
        steps.push(Step::new(format!("reject-{case}"), vec![
            "xtask".into(), "freeze-formats".into(), "--check".into(),
            "--defect-case".into(), case.into(), "--json".into(),
        ], expect));
    }
    Script {
        name: "format-exit-transition".into(),
        description: "Check live M0 decoder coverage, strict exit and rehashed inventory defects".into(),
        world_id: "sim-format-exit-001".into(),
        seed: 110,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// BD-034 decoder, golden, migration and dependency checks plus all five isolated defects.
#[must_use]
pub fn formats_freeze_e2e_script() -> Script {
    let clean_expect = format_expectation(false);

    let mut steps = vec![Step::new(
        "live-repo-freeze-formats-check",
        vec![
            "xtask".to_owned(),
            "freeze-formats".to_owned(),
            "--check".to_owned(),
            "--log-file".to_owned(),
            "target/test-logs/formats-freeze-detail.jsonl".to_owned(),
            "--json".to_owned(),
        ],
        clean_expect,
    )];

    let defect_expectations: &[(&str, &str)] = &[
        ("byte-flip", "FMT-CAS-1"),
        ("unversioned-field", "FMT-CERT-1"),
        ("missing-migration", "FMT-LEDGER-1"),
        ("serde-in-binary-crate", "fdcare-ledger"),
        ("sibling-persisted-type", "fdcare-ledger"),
    ];
    for &(case, expected_format) in defect_expectations {
        let neg_expect = Expect::ok()
            .with_exit(8)
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|e| e.with_json_path("/command", JsonValue::str("freeze-formats")))
            .and_then(|e| e.with_json_path("/defect_case", JsonValue::str(case)))
            .and_then(|e| e.with_json_path("/format_id", JsonValue::str(expected_format)))
            .expect("formats-freeze defect expectation");
        steps.push(Step::new(
            format!("defect-{case}"),
            vec![
                "xtask".to_owned(),
                "freeze-formats".to_owned(),
                "--check".to_owned(),
                "--defect-case".to_owned(),
                case.to_owned(),
                "--json".to_owned(),
            ],
            neg_expect,
        ));
    }

    Script {
        name: "formats-freeze".to_owned(),
        description: "BD-034 verifies all 63 Appendix K rows, their frozen codecs, fuzz targets, dependency rules and five isolated defects".to_owned(),
        world_id: "sim-formats-001".to_owned(),
        seed: 34,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Built-in BD-054 `e2e:check-envelopes` script (`GATE-ENV-DC-01`, `FMT-ENV-1`, `R3-M22`).
///
/// Runs `xtask check-envelopes --json` on the live repository (asserting 100% of active M0 verb
/// goldens, 7 BD-034 format-freeze vectors including N−1 `"0.9"` reader, `registries/formats.toml`
/// digests + `fuzz:fmt-env-1`, all 81 `BatchStream` exit-precedence pairs, interrupted/resumed
/// batch, mixed `Unknown` + hard refusal exit `9`, and >32 KiB `ProtectedContinuation` paging),
/// then checks the freeze reader, the nine original negatives and the inventory defects.
#[must_use]
pub fn check_envelopes_e2e_script() -> Script {
    let clean_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-ENV-DC-01")))
        .and_then(|e| e.with_json_path("/format", JsonValue::str("FMT-ENV-1")))
        .and_then(|e| e.with_json_path("/active_m0_verbs_checked", JsonValue::Int(62)))
        .and_then(|e| e.with_json_path("/freeze_vectors_checked", JsonValue::Int(7)))
        .and_then(|e| e.with_json_path("/reviewed_extras_checked", JsonValue::Int(3)))
        .and_then(|e| {
            e.with_json_path(
                "/goldens_manifest_digest",
                JsonValue::str("58ccf23f6540538bd08e2d52e2c9da5cfeffa3826ab600f1fe2a4db9113b822d"),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/full_manifest_digest",
                JsonValue::str("7f1c582d6cdc9a392c1ae803fc7f741a13eba555aff6a60059f47a57e1885e6b"),
            )
        })
        .and_then(|e| e.with_json_path("/n_minus_1_verified", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/formats_toml_verified", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/exit_precedence_pairs_verified", JsonValue::Int(81)))
        .and_then(|e| e.with_json_path("/r3_m22_interrupted_resumed", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/r3_m22_mixed_unknown_exit_9", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/fuzz_cap_breaches", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/fuzz_untrusted_escapes", JsonValue::Int(0)))
        .expect("check-envelopes clean expectation");

    let mut steps = vec![
        Step::new(
            "live-repo-gate-env-dc-01",
            vec![
                "xtask".to_owned(),
                "check-envelopes".to_owned(),
                "--json".to_owned(),
            ],
            clean_expect,
        )
        .with_provenance(),
    ];

    let log = "target/test-logs/check-envelopes-freeze.jsonl";
    steps.push(Step::new(
        "live-repo-freeze-formats",
        [
            "xtask",
            "freeze-formats",
            "--check",
            "--json",
            "--log-file",
            log,
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        format_expectation(false).with_evidence(PathPat::Exact(log.to_owned())),
    ));

    for &case in crate::envelopes::NEGATIVE_ENVELOPE_CASES {
        let (exp_code, exp_exit) = crate::envelopes::expected_negative_code_and_exit(case)
            .expect("registered negative envelope case");
        let neg_expect = Expect::ok()
            .with_exit(i32::from(exp_exit))
            .with_refusal(RefusalCode::from_u16(exp_code))
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-ENV-DC-01")))
            .and_then(|e| e.with_json_path("/planted", JsonValue::str(case)))
            .expect("check-envelopes negative expectation");
        steps.push(Step::new(
            format!("negative-{case}"),
            vec![
                "xtask".to_owned(),
                "check-envelopes".to_owned(),
                "--planted".to_owned(),
                case.to_owned(),
                "--json".to_owned(),
            ],
            neg_expect,
        ));
    }

    Script {
        name: "check-envelopes".to_owned(),
        description: "BD-054 GATE-ENV-DC-01: all active M0 verbs, freeze and extra vectors, epistemic fold, N-1 reader, R3-M22 streams/32KiB paging, fuzz:fmt-env-1 and isolated defects".to_owned(),
        world_id: "sim-envelopes-001".to_owned(),
        seed: 54,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Composed WP-05 M0 end-to-end script (`fdc-program-upi.1.83`, `e2e:wp-05-m0`):
///
/// Drives BD-007 (registry check, CODEOWNERS, digests, active M0 compile -> staged registries
/// bundle) -> BD-028 (`GATE-REG-01` + live compiled `fdcare` binary consuming BD-007's staged
/// registries via `FDCARE_REGISTRIES_DIR` for `robot-docs`, `why 490`, `refusal explain 237`,
/// and capturing a live `FMT-ENV-1` refusal envelope) -> BD-029 (`NoClaimLexicon` loaded from
/// BD-007's staged `no_claim_words.toml`, `golden:flags-false`, and `G-ENV-1` flag verification
/// directly over BD-028's live `fdcare` envelope), followed by cross-component negative tests
/// (`526`, `212`, `346`, `490`, `237`) and live `fdcare` hard-rule probes (`524` reserved act,
/// `325` Real-lane closed).
#[must_use]
pub fn wp05_m0_e2e_script() -> Script {
    let reg_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-007")))
        .and_then(|e| e.with_json_path("/milestone", JsonValue::str("M0")))
        .and_then(|e| e.with_json_path("/protected_owners_verified", JsonValue::Int(13)))
        .and_then(|e| e.with_json_path("/active_refusals", JsonValue::Int(360)))
        .and_then(|e| e.with_json_path("/active_families", JsonValue::Int(71)))
        .and_then(|e| e.with_json_path("/active_no_claim_words", JsonValue::Int(14)))
        .and_then(|e| e.with_json_path("/distribution_targets_empty", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp05/registries-bundle.json".to_owned())))
        .expect("wp05-m0 registries bundle expectation");

    let refusals_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-028")))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-REG-01")))
        .and_then(|e| e.with_json_path("/mismatches", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/active_codes", JsonValue::Int(360)))
        .and_then(|e| e.with_json_path("/tombstoned_codes", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/families", JsonValue::Int(71)))
        .and_then(|e| e.with_json_path("/robot_docs_digests_match_bd007", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/code_490_exit", JsonValue::Int(7)))
        .and_then(|e| e.with_json_path("/code_490_family", JsonValue::str("GUARD")))
        .and_then(|e| e.with_json_path("/code_237_exit", JsonValue::Int(8)))
        .and_then(|e| e.with_json_path("/code_237_family", JsonValue::str("VERIFY")))
        .and_then(|e| {
            e.with_json_path(
                "/code_237_fix_hint",
                JsonValue::str("output quarantined (G-ENV-1)"),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/live_envelope_refusal_code",
                JsonValue::str("FDCARE-REF-346"),
            )
        })
        .map(|e| {
            e.with_evidence(PathPat::Exact("wp05/refusals-handoff.json".to_owned()))
                .with_evidence(PathPat::Exact("wp05/live-fdcare-envelope.json".to_owned()))
        })
        .expect("wp05-m0 refusals handoff expectation");

    let noclaim_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-029")))
        .and_then(|e| e.with_json_path("/lexicon_words", JsonValue::Int(14)))
        .and_then(|e| e.with_json_path("/flag_count", JsonValue::Int(12)))
        .and_then(|e| e.with_json_path("/golden_flags_false_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/live_fdcare_envelope_flags_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/bd028_fix_parity_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/clean_text_ok", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp05/noclaim-handoff.json".to_owned())))
        .expect("wp05-m0 noclaim handoff expectation");

    let live_why_490_expect = Expect::ok()
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| e.with_json_path("/data/why/id", JsonValue::str("FDCARE-REF-490")))
        .and_then(|e| e.with_json_path("/data/why/code", JsonValue::str("490")))
        .and_then(|e| e.with_json_path("/data/why/name", JsonValue::str("NoClaimWording")))
        .and_then(|e| e.with_json_path("/data/why/family", JsonValue::str("GUARD")))
        .and_then(|e| e.with_json_path("/data/why/exit", JsonValue::str("7")))
        .and_then(|e| {
            e.with_json_path("/data/why/recovery_class", JsonValue::str("ReviseRequest"))
        })
        .and_then(|e| {
            e.with_json_path(
                "/data/why/fix_hint",
                JsonValue::str(
                    "`fdcare robot-docs lexicon` lists permitted forms; the claim is the flag holder's",
                ),
            )
        })
        .expect("wp05-m0 live fdcare why 490 expectation");

    let neg_missing_ref_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(526))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/rule", JsonValue::str("h1.xref.resolve")))
        .and_then(|e| e.with_json_path("/file", JsonValue::str("registries/verbs.toml")))
        .and_then(|e| e.with_json_path("/missing_code", JsonValue::Int(999)))
        .expect("wp05-m0 missing refusal reference expectation");

    let neg_pii_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(212))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/rule", JsonValue::str("h1.pii.forbidden")))
        .and_then(|e| e.with_json_path("/file", JsonValue::str("registries/verbs.toml")))
        .expect("wp05-m0 registry PII expectation");

    let neg_unknown_code_expect = Expect::ok()
        .with_exit(2)
        .with_refusal(RefusalCode::from_u16(346))
        .with_json_path("/status", JsonValue::str("refused"))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(2)))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-346")))
        .and_then(|e| e.with_json_path("/refusal/family", JsonValue::str("AUTH-USAGE")))
        .expect("wp05-m0 unknown code 346 expectation");

    let neg_noclaim_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(490))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/guard", JsonValue::str("G-NOCLAIM-DC")))
        .and_then(|e| e.with_json_path("/catalog_verified", JsonValue::Bool(true)))
        .and_then(|e| {
            e.with_json_path(
                "/refusal_fix",
                JsonValue::str(
                    "`fdcare robot-docs lexicon` lists permitted forms; the claim is the flag holder's",
                ),
            )
        })
        .expect("wp05-m0 noclaim consumer 490 expectation");

    let neg_tampered_flag_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(237))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/guard", JsonValue::str("G-ENV-1")))
        .and_then(|e| e.with_json_path("/reason", JsonValue::str("flag_not_false")))
        .and_then(|e| {
            e.with_json_path(
                "/tampered_flag",
                JsonValue::str("regulatory_compliance_claim"),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/refusal_fix",
                JsonValue::str("output quarantined (G-ENV-1)"),
            )
        })
        .expect("wp05-m0 tampered flag 237 expectation");

    let hard_reserved_act_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(524))
        .with_json_path("/status", JsonValue::str("refused"))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(8)))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-524")))
        .and_then(|e| e.with_json_path("/refusal/family", JsonValue::str("SCOPE-VERIFY")))
        .expect("wp05-m0 reserved act unrepresentable expectation");

    let hard_real_closed_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(325))
        .with_json_path("/status", JsonValue::str("refused"))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(7)))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-325")))
        .and_then(|e| e.with_json_path("/refusal/fix_cmd/verb", JsonValue::str("world list")))
        .expect("wp05-m0 real lane closed 325 expectation");

    Script {
        name: "wp-05-m0".to_owned(),
        description: "WP-05 M0 composed e2e: BD-007 registries -> BD-028 GATE-REG-01 & live fdcare why/robot-docs -> BD-029 lexicon & golden:flags-false + 526/212/346/490/237/524/325 refusals".to_owned(),
        world_id: "sim-wp05-m0-001".to_owned(),
        seed: 5,
        steps: vec![
            Step::new(
                "bd007-registries-handoff",
                vec![
                    "xtask".to_owned(),
                    "wp05-m0".to_owned(),
                    "registries-bundle".to_owned(),
                    "--out".to_owned(),
                    "wp05/registries-bundle.json".to_owned(),
                ],
                reg_expect,
            ),
            Step::new(
                "bd028-refusals-and-fdcare-why-handoff",
                vec![
                    "xtask".to_owned(),
                    "wp05-m0".to_owned(),
                    "refusals-handoff".to_owned(),
                    "--bundle".to_owned(),
                    "wp05/registries-bundle.json".to_owned(),
                    "--out".to_owned(),
                    "wp05/refusals-handoff.json".to_owned(),
                ],
                refusals_expect,
            ),
            Step::new(
                "bd029-lexicon-and-flags-false-handoff",
                vec![
                    "xtask".to_owned(),
                    "wp05-m0".to_owned(),
                    "lexicon-flags-handoff".to_owned(),
                    "--bundle".to_owned(),
                    "wp05/registries-bundle.json".to_owned(),
                    "--refusals".to_owned(),
                    "wp05/refusals-handoff.json".to_owned(),
                    "--out".to_owned(),
                    "wp05/noclaim-handoff.json".to_owned(),
                ],
                noclaim_expect,
            ),
            Step::new(
                "fdcare-live-why-490",
                vec![
                    "fdcare".to_owned(),
                    "why".to_owned(),
                    "490".to_owned(),
                    "--json".to_owned(),
                ],
                live_why_490_expect,
            ),
            Step::new(
                "neg-cross-registry-missing-refusal-526",
                vec![
                    "xtask".to_owned(),
                    "wp05-m0".to_owned(),
                    "neg-registry-missing-refusal".to_owned(),
                    "--bundle".to_owned(),
                    "wp05/registries-bundle.json".to_owned(),
                ],
                neg_missing_ref_expect,
            ),
            Step::new(
                "neg-bd007-pii-in-registry-212",
                vec![
                    "xtask".to_owned(),
                    "wp05-m0".to_owned(),
                    "neg-registry-pii".to_owned(),
                    "--bundle".to_owned(),
                    "wp05/registries-bundle.json".to_owned(),
                ],
                neg_pii_expect,
            ),
            Step::new(
                "neg-bd028-fdcare-unknown-code-346",
                vec![
                    "fdcare".to_owned(),
                    "why".to_owned(),
                    "999".to_owned(),
                    "--json".to_owned(),
                ],
                neg_unknown_code_expect,
            ),
            Step::new(
                "neg-bd029-noclaim-consumer-bytes-490",
                vec![
                    "xtask".to_owned(),
                    "wp05-m0".to_owned(),
                    "neg-noclaim-consumer".to_owned(),
                    "--bundle".to_owned(),
                    "wp05/registries-bundle.json".to_owned(),
                ],
                neg_noclaim_expect,
            ),
            Step::new(
                "neg-bd029-tampered-envelope-flag-237",
                vec![
                    "xtask".to_owned(),
                    "wp05-m0".to_owned(),
                    "neg-tampered-flag".to_owned(),
                    "--refusals".to_owned(),
                    "wp05/refusals-handoff.json".to_owned(),
                ],
                neg_tampered_flag_expect,
            ),
            Step::new(
                "hard-rule-no-agent-reserved-act-524",
                vec![
                    "fdcare".to_owned(),
                    "act".to_owned(),
                    "attest".to_owned(),
                    "DispositionReleased".to_owned(),
                    "--json".to_owned(),
                ],
                hard_reserved_act_expect,
            ),
            Step::new(
                "hard-rule-real-lane-closed-325",
                vec![
                    "fdcare".to_owned(),
                    "--world".to_owned(),
                    "real-prod-001".to_owned(),
                    "why".to_owned(),
                    "340".to_owned(),
                    "--json".to_owned(),
                ],
                hard_real_closed_expect,
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Composed WP-04 M0 end-to-end script (`fdc-program-upi.1.82`, `e2e:wp-04-m0`):
///
/// Drives all seven WP-04 M0 beads (`BD-011`, `BD-021`, `BD-023`, `BD-013`, `BD-014`, `BD-015`,
/// `BD-016`) through the real compiled never-shipped `fdcare-lab` binary and `xtask` gate runners
/// inside one isolated Sim sandbox (`sim-wp04-m0-001`, seed `4`, zero mocks, zero network),
/// chaining on-disk JSON handoff artifacts under `wp04/` and culminating in ONE unified
/// single-`Cx` composed flow (`sec` + `KernelCtl` + `a1` + `a2` + `b` + 12 fed oracles under ONE
/// `LabRuntime` and ONE root `ProcessRegion(fdcare)` `Cx`), followed by cross-component and
/// per-refusal negatives (`510`, `511`, `512`, `513`, `518`, `519`, `235`, `lab-run` oracle leak)
/// and program hard-rule probes (`340` reserved act by agent, `325` Real lane closed).
#[must_use]
pub fn wp04_m0_e2e_script() -> Script {
    let expected_feats = JsonValue::Array(vec![
        JsonValue::str("process"),
        JsonValue::str("slim-runtime-profile"),
    ]);
    let expected_offline_skipped =
        JsonValue::Array(vec![JsonValue::str("sec_e_loopback_positive_control")]);

    let bd011_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-011")))
        .and_then(|e| e.with_json_path("/asupersync_version", JsonValue::str("0.7.0")))
        .and_then(|e| e.with_json_path("/resolved_asupersync_ids", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/active_cx_roots", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/zero_random_caps", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/cap_monotone_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/kernel_ctl_cancel_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/explicit_handles_isolated", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/gate_sub_01_ok", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp04/bd011-single-cx.json".to_owned())))
        .expect("wp04-m0 bd011 expectation is well-formed");

    let bd021_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-021")))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-AS-RUN-01")))
        .and_then(|e| e.with_json_path("/all_three_equal", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/default_features", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/production_features", expected_feats.clone()))
        .and_then(|e| e.with_json_path("/lab_features", expected_feats.clone()))
        .and_then(|e| e.with_json_path("/cargo_test_features", expected_feats))
        .and_then(|e| e.with_json_path("/ingest_closure_isolated", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/all_features_hits", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/matches_bd011_pin", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp04/bd021-features.json".to_owned())))
        .expect("wp04-m0 bd021 expectation is well-formed");

    let bd023_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-023")))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-AS-SEC-01")))
        .and_then(|e| e.with_json_path("/assertions_passed", JsonValue::Int(6)))
        .and_then(|e| e.with_json_path("/expected_child_inheritance", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/cap_monotone_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/gate_sec_01_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/sec_variant", JsonValue::str("offline_net_denied")))
        .and_then(|e| e.with_json_path("/skipped", expected_offline_skipped))
        .and_then(|e| e.with_json_path("/fed_oracle_count", JsonValue::Int(12)))
        .and_then(|e| e.with_json_path("/all_oracles_ok", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp04/bd023-sec.json".to_owned())))
        .expect("wp04-m0 bd023 expectation is well-formed");

    let bd013_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-013")))
        .and_then(|e| e.with_json_path("/fed_oracle_count", JsonValue::Int(12)))
        .and_then(|e| e.with_json_path("/zero_lab_test_macro", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/never_shipped_verified", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/suites_passed", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/all_oracles_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/sec_variant", JsonValue::str("offline_net_denied")))
        .map(|e| e.with_evidence(PathPat::Exact("wp04/bd013-lab.json".to_owned())))
        .expect("wp04-m0 bd013 expectation is well-formed");

    let bd014_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-014")))
        .and_then(|e| e.with_json_path("/suite", JsonValue::str("a1")))
        .and_then(|e| e.with_json_path("/total_await_points", JsonValue::Int(384)))
        .and_then(|e| e.with_json_path("/seeds_passed", JsonValue::Int(5)))
        .and_then(|e| e.with_json_path("/zero_catch_unwind", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/all_oracles_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/gate_record_a1_passed_seeds", JsonValue::Int(1000)))
        .map(|e| e.with_evidence(PathPat::Exact("wp04/bd014-a1.json".to_owned())))
        .expect("wp04-m0 bd014 expectation is well-formed");

    let bd015_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-015")))
        .and_then(|e| e.with_json_path("/suite", JsonValue::str("a2")))
        .and_then(|e| e.with_json_path("/seeds_passed", JsonValue::Int(6)))
        .and_then(|e| e.with_json_path("/all_fault_kinds_covered", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/prefix_quarantine_235_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/all_oracles_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/gate_record_a2_passed_seeds", JsonValue::Int(1000)))
        .map(|e| e.with_evidence(PathPat::Exact("wp04/bd015-a2.json".to_owned())))
        .expect("wp04-m0 bd015 expectation is well-formed");

    let bd016_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-016")))
        .and_then(|e| e.with_json_path("/suite", JsonValue::str("b")))
        .and_then(|e| e.with_json_path("/single_cx_composed", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/active_cx_roots", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/sec_variant", JsonValue::str("offline_net_denied")))
        .and_then(|e| e.with_json_path("/sec_assertions_passed", JsonValue::Int(6)))
        .and_then(|e| e.with_json_path("/a1_cancel_recovered", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/a2_fault_recovered", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/b_premature_close_518", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/b_spawn_count", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/b_five_scenarios_passed", JsonValue::Int(5)))
        .and_then(|e| e.with_json_path("/quiescent", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/fed_oracle_count", JsonValue::Int(12)))
        .and_then(|e| e.with_json_path("/all_oracles_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/gate_record_b_passed_seeds", JsonValue::Int(1000)))
        .map(|e| e.with_evidence(PathPat::Exact("wp04/bd016-composed.json".to_owned())))
        .expect("wp04-m0 bd016 expectation is well-formed");

    let neg_510_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(510))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("drop or airlock it")))
        .and_then(|e| e.with_json_path("/active_cx_roots", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/second_cx_refused", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/duplicate_lock_refused", JsonValue::Bool(true)))
        .expect("wp04-m0 510 expectation is well-formed");

    let neg_511_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(511))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("take KernelCtl")))
        .expect("wp04-m0 511 expectation is well-formed");

    let neg_512_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(512))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-AS-RUN-01")))
        .and_then(|e| e.with_json_path("/planted", JsonValue::str("lab-extra-feature")))
        .expect("wp04-m0 512 expectation is well-formed");

    let neg_513_expect = Expect::ok()
        .with_exit(6)
        .with_refusal(RefusalCode::from_u16(513))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("xtask stack drift")))
        .expect("wp04-m0 513 expectation is well-formed");

    let neg_518_expect = Expect::ok()
        .with_exit(6)
        .with_refusal(RefusalCode::from_u16(518))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("retry after quiescence")))
        .and_then(|e| e.with_json_path("/quiescent", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/outliving_child_detected", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/failed_oracles/0", JsonValue::str("task_leak")))
        .and_then(|e| e.with_json_path("/failed_oracles/1", JsonValue::str("quiescence")))
        .expect("wp04-m0 518 expectation is well-formed");

    let neg_519_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(519))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("protected delegation")))
        .and_then(|e| e.with_json_path("/mint_refused_519", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/verify_refused_519", JsonValue::Bool(true)))
        .expect("wp04-m0 519 expectation is well-formed");

    let neg_235_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(235))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| {
            e.with_json_path(
                "/refusal_fix",
                JsonValue::str("never repaired in place; fdcare ledger verify --cell custody"),
            )
        })
        .and_then(|e| e.with_json_path("/raw_bytes_preserved", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/cell_quarantined", JsonValue::Bool(true)))
        .expect("wp04-m0 235 expectation is well-formed");

    let neg_lab_leak_expect = Expect::ok()
        .with_exit(8)
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/planted_leak", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/fed_oracle_count", JsonValue::Int(12)))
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
        .and_then(|e| e.with_json_path("/records/0/quiescent", JsonValue::Bool(false)))
        .expect("wp04-m0 lab leak expectation is well-formed");

    let hard_340_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(340))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/act_id", JsonValue::str("DispositionReleased")))
        .and_then(|e| {
            e.with_json_path(
                "/refusal_fix",
                JsonValue::str("fdcare act packet Unit DispositionReleased"),
            )
        })
        .expect("wp04-m0 340 expectation is well-formed");

    let hard_325_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(325))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("fdcare world list")))
        .expect("wp04-m0 325 expectation is well-formed");

    Script {
        name: "wp-04-m0".to_owned(),
        description: "WP-04 M0 composed e2e: BD-011 single Cx/KernelCtl -> BD-021 feature parity -> BD-023 GATE-AS-SEC-01 -> BD-013 fdcare-lab 12 oracles -> BD-014 a1 -> BD-015 a2 -> BD-016 unified single-Cx flow + 510/511/512/513/518/519/235/leak/340/325 negatives".to_owned(),
        world_id: "sim-wp04-m0-001".to_owned(),
        seed: 4,
        steps: vec![
            Step::new(
                "bd011-single-cx-regions-kernelctl",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "bd011-single-cx".to_owned(),
                    "--out".to_owned(),
                    "wp04/bd011-single-cx.json".to_owned(),
                ],
                bd011_expect,
            ),
            Step::new(
                "bd021-feature-parity",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "bd021-features".to_owned(),
                    "--single-cx".to_owned(),
                    "wp04/bd011-single-cx.json".to_owned(),
                    "--out".to_owned(),
                    "wp04/bd021-features.json".to_owned(),
                ],
                bd021_expect,
            ),
            Step::new(
                "bd023-sec-capabilities-macaroons-io",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "bd023-sec".to_owned(),
                    "--single-cx".to_owned(),
                    "wp04/bd011-single-cx.json".to_owned(),
                    "--features".to_owned(),
                    "wp04/bd021-features.json".to_owned(),
                    "--out".to_owned(),
                    "wp04/bd023-sec.json".to_owned(),
                ],
                bd023_expect,
            ),
            Step::new(
                "bd013-lab-harness-oracles",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "bd013-lab".to_owned(),
                    "--sec".to_owned(),
                    "wp04/bd023-sec.json".to_owned(),
                    "--out".to_owned(),
                    "wp04/bd013-lab.json".to_owned(),
                ],
                bd013_expect,
            ),
            Step::new(
                "bd014-suite-a1-cancel-panic",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "bd014-a1".to_owned(),
                    "--lab".to_owned(),
                    "wp04/bd013-lab.json".to_owned(),
                    "--out".to_owned(),
                    "wp04/bd014-a1.json".to_owned(),
                ],
                bd014_expect,
            ),
            Step::new(
                "bd015-suite-a2-seeded-kills",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "bd015-a2".to_owned(),
                    "--a1".to_owned(),
                    "wp04/bd014-a1.json".to_owned(),
                    "--out".to_owned(),
                    "wp04/bd015-a2.json".to_owned(),
                ],
                bd015_expect,
            ),
            Step::new(
                "bd016-single-cx-composed-episode",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "bd016-composed".to_owned(),
                    "--single-cx".to_owned(),
                    "wp04/bd011-single-cx.json".to_owned(),
                    "--features".to_owned(),
                    "wp04/bd021-features.json".to_owned(),
                    "--sec".to_owned(),
                    "wp04/bd023-sec.json".to_owned(),
                    "--lab".to_owned(),
                    "wp04/bd013-lab.json".to_owned(),
                    "--a1".to_owned(),
                    "wp04/bd014-a1.json".to_owned(),
                    "--a2".to_owned(),
                    "wp04/bd015-a2.json".to_owned(),
                    "--out".to_owned(),
                    "wp04/bd016-composed.json".to_owned(),
                ],
                bd016_expect,
            ),
            Step::new(
                "neg-cross-second-cx-runtime-510",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "neg-second-cx".to_owned(),
                    "--single-cx".to_owned(),
                    "wp04/bd011-single-cx.json".to_owned(),
                ],
                neg_510_expect,
            ),
            Step::new(
                "neg-bd011-stray-cx-outside-runtime-511",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "neg-cx-outside-runtime".to_owned(),
                ],
                neg_511_expect,
            ),
            Step::new(
                "neg-bd021-feature-parity-drift-512",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "neg-feature-drift-512".to_owned(),
                ],
                neg_512_expect,
            ),
            Step::new(
                "neg-bd011-stack-lock-drift-513",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "neg-stack-lock-drift".to_owned(),
                ],
                neg_513_expect,
            ),
            Step::new(
                "neg-cross-region-outlives-episode-518",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "neg-region-outlives-episode".to_owned(),
                    "--composed".to_owned(),
                    "wp04/bd016-composed.json".to_owned(),
                ],
                neg_518_expect,
            ),
            Step::new(
                "neg-bd023-legacy-macaroon-caveat-519",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "neg-legacy-caveat".to_owned(),
                ],
                neg_519_expect,
            ),
            Step::new(
                "neg-bd015-prefix-corrupt-quarantine-235",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "neg-prefix-corrupt-235".to_owned(),
                ],
                neg_235_expect,
            ),
            Step::new(
                "neg-bd013-lab-oracle-task-leak",
                vec![
                    "xtask".to_owned(),
                    "lab-run".to_owned(),
                    "--suite".to_owned(),
                    "a1".to_owned(),
                    "--seed".to_owned(),
                    "4".to_owned(),
                    "--planted-leak".to_owned(),
                    "--json".to_owned(),
                ],
                neg_lab_leak_expect,
            ),
            Step::new(
                "hard-rule-reserved-act-by-agent-340",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "refuse-340".to_owned(),
                ],
                hard_340_expect,
            ),
            Step::new(
                "hard-rule-real-lane-closed-325",
                vec![
                    "xtask".to_owned(),
                    "wp04-m0".to_owned(),
                    "refuse-325".to_owned(),
                ],
                hard_325_expect,
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Composed WP-02 M0 end-to-end script (`fdc-program-upi.1.80`, `e2e:wp-02-m0`).
///
/// BD-002 (workspace members, `FD-RUST-00` toolchain files and `rustc`, `check-deps`) ->
/// BD-019 (`GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`) and BD-020 (`stack drift`,
/// `GATE-SUB-01` without building the ingest binary, `GATE-PIN-BUMP` dry run) -> BD-060 (compiled
/// `fdcare scope status`, `stack show`, `crate contract <each admitted crate>` agreeing with the
/// tree digests BD-019/BD-020 recorded) and BD-225 (the `fdcare-ingest` airlock row's shape and its
/// recomputed closure digest; the host-bound binary digest is not compared). One negative step per
/// refusal the beads introduce (`510`–`515`, `524`–`526`), each on a sandbox copy whose pristine
/// state passes first, plus the BD-060 `524` refusals and the `524`/`325` hard-rule probes.
#[must_use]
pub fn wp02_m0_e2e_script() -> Script {
    let x = |args: &[&str]| -> Vec<String> {
        ["xtask", "wp02-m0"]
            .iter()
            .chain(args.iter())
            .map(|s| (*s).to_owned())
            .collect()
    };
    let f = |args: &[&str]| -> Vec<String> {
        std::iter::once("fdcare")
            .chain(args.iter().copied())
            .map(str::to_owned)
            .collect()
    };
    let with = |base: Expect, paths: &[(&str, JsonValue)]| -> Expect {
        paths
            .iter()
            .try_fold(base, |e, (p, v)| e.with_json_path(p, v.clone()))
            .expect("wp02-m0 expectation is well-formed")
    };
    let positive = |bead: &str, out: &str, paths: &[(&str, JsonValue)]| -> Expect {
        let base = with(
            Expect::ok(),
            &[("/ok", JsonValue::Bool(true)), ("/bead", JsonValue::str(bead))],
        );
        with(base, paths).with_evidence(PathPat::Exact(out.to_owned()))
    };
    let neg = |name: &str, step: &str, bead: &str, exit: i32, code: u16| -> Step {
        let base = Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code));
        Step::new(
            name,
            x(&[step]),
            with(
                base,
                &[
                    ("/ok", JsonValue::Bool(false)),
                    ("/bead", JsonValue::str(bead)),
                    ("/control_passed", JsonValue::Bool(true)),
                    ("/exit_code", JsonValue::Int(i128::from(exit))),
                ],
            ),
        )
    };
    let fdcare_524 = |extra: &[(&str, JsonValue)]| -> Expect {
        let base = with(
            Expect::ok()
                .with_exit(8)
                .with_refusal(RefusalCode::from_u16(524)),
            &[
                ("/status", JsonValue::str("refused")),
                ("/refusal/code", JsonValue::str("FDCARE-REF-524")),
                ("/refusal/family", JsonValue::str("SCOPE-VERIFY")),
            ],
        );
        with(base, extra)
    };
    let fix_524 = [(
        "/refusal/fix_hint",
        JsonValue::str("wait, or draft an amendment"),
    )];

    let bd002 = "wp02/bd002-workspace-toolchain.json";
    let bd019 = "wp02/bd019-scope-layer-contract.json";
    let bd020 = "wp02/bd020-stack-lock-drift.json";
    let bd060 = "wp02/bd060-scope-stack-verbs.json";
    let bd225 = "wp02/bd225-ingest-airlock-row.json";

    Script {
        name: "wp-02-m0".to_owned(),
        description: "WP-02 M0 composed e2e: BD-002 workspace/toolchain/deps -> BD-019 scope, layer, contract gates -> BD-020 stack drift, GATE-SUB-01, pin-bump dry run -> BD-060 fdcare scope/stack/contract reads agree with the tree -> BD-225 ingest airlock row and closure digest (binary digest host-bound, not compared) + 510-515/524-526 negatives on sandbox copies & 524/325 probes".to_owned(),
        world_id: "sim-wp02-m0-001".to_owned(),
        seed: 2,
        steps: vec![
            Step::new(
                "bd002-workspace-toolchain",
                x(&["bd002-workspace-toolchain", "--out", bd002]),
                positive(
                    "BD-002",
                    bd002,
                    &[
                        ("/toolchain_channel", JsonValue::str("nightly-2026-08-31")),
                        ("/ingest_toolchain_channel", JsonValue::str("nightly-2026-08-31")),
                        ("/rustc_release", JsonValue::str("1.100.0-nightly")),
                        ("/main_member_count", JsonValue::Int(10)),
                        ("/main_members_match_m0", JsonValue::Bool(true)),
                        ("/ingest_crates/0", JsonValue::str("fdcare-ingest")),
                        ("/ingest_separate_workspace", JsonValue::Bool(true)),
                        ("/ingest_excluded", JsonValue::Bool(true)),
                        ("/core_dependency_count", JsonValue::Int(0)),
                        ("/deny_bans_verified", JsonValue::Int(13)),
                        ("/cargo_check_run", JsonValue::Bool(false)),
                    ],
                ),
            ),
            Step::new(
                "bd019-scope-layer-contract",
                x(&["bd019-scope-layer-contract", "--workspace", bd002, "--out", bd019]),
                positive(
                    "BD-019",
                    bd019,
                    &[
                        ("/active_milestone", JsonValue::str("M0")),
                        ("/max_main_crates", JsonValue::Int(12)),
                        ("/main_crate_count", JsonValue::Int(10)),
                        ("/ingest_crates/0", JsonValue::str("fdcare-ingest")),
                        ("/core_dependency_count", JsonValue::Int(0)),
                        ("/contract_checked_crates", JsonValue::Int(11)),
                        ("/upstream_members_agree", JsonValue::Bool(true)),
                    ],
                ),
            ),
            Step::new(
                "bd020-stack-lock-drift",
                x(&["bd020-stack-lock-drift", "--workspace", bd002, "--out", bd020]),
                positive(
                    "BD-020",
                    bd020,
                    &[
                        ("/drift_findings", JsonValue::Int(0)),
                        ("/fd_rust_00_pin", JsonValue::str("nightly-2026-08-31")),
                        ("/toolchain_agrees_with_bd002", JsonValue::Bool(true)),
                        ("/main_asupersync_ids", JsonValue::Int(1)),
                        ("/banned_crates", JsonValue::Int(0)),
                        ("/stray_cx", JsonValue::Int(0)),
                        ("/pin_bump_row", JsonValue::str("FD-AS-00")),
                        ("/pin_bump_within_budget", JsonValue::Bool(true)),
                        ("/live_lock_untouched", JsonValue::Bool(true)),
                    ],
                ),
            ),
            Step::new(
                "bd060-scope-stack-verbs",
                x(&["bd060-scope-stack-verbs", "--scope", bd019, "--stack", bd020, "--out", bd060]),
                positive(
                    "BD-060",
                    bd060,
                    &[
                        ("/active_milestone", JsonValue::str("M0")),
                        ("/allowlist_digest_agrees", JsonValue::Bool(true)),
                        ("/main_crates_agree", JsonValue::Bool(true)),
                        ("/lock_digest_agrees", JsonValue::Bool(true)),
                        ("/row_ids_agree", JsonValue::Bool(true)),
                        ("/read_only", JsonValue::Bool(true)),
                        ("/contracts_read", JsonValue::Int(11)),
                        ("/contract_digests_agree", JsonValue::Int(11)),
                        ("/lock_unchanged", JsonValue::Bool(true)),
                    ],
                ),
            ),
            Step::new(
                "bd225-ingest-airlock-row",
                x(&["bd225-ingest-airlock-row", "--workspace", bd002, "--stack", bd020, "--out", bd225]),
                positive(
                    "BD-225",
                    bd225,
                    &[
                        ("/row_id", JsonValue::str("airlock-fdcare-ingest")),
                        ("/bins/0", JsonValue::str("fdcare-ingest")),
                        ("/effect_class", JsonValue::str("Pure")),
                        ("/closure_equals_producer", JsonValue::Bool(true)),
                        ("/closure_agrees_with_bd020", JsonValue::Bool(true)),
                        ("/build_env_names_pinned_rustc", JsonValue::Bool(true)),
                        ("/binary_digest_compared", JsonValue::Bool(false)),
                    ],
                ),
            ),
            neg("neg-512-rider-crate-in-main", "neg-512-rider-crate", "BD-002", 8, 512),
            neg("neg-513-toolchain-drift", "neg-513-toolchain-drift", "BD-020", 6, 513),
            neg("neg-524-extra-crate-dir", "neg-524-extra-crate", "BD-019", 8, 524),
            neg("neg-525-layer-back-edge", "neg-525-back-edge", "BD-019", 8, 525),
            neg("neg-526-contract-heading-missing", "neg-526-missing-heading", "BD-019", 8, 526),
            neg("neg-510-second-runtime-id", "neg-510-second-runtime-id", "BD-020", 8, 510),
            neg("neg-511-stray-cx", "neg-511-stray-cx", "BD-020", 8, 511),
            Step::new(
                "neg-524-crate-contract-not-admitted",
                f(&["crate", "contract", "fdcare-mcp", "--json"]),
                fdcare_524(&fix_524),
            ),
            Step::new(
                "neg-524-verb-above-milestone",
                f(&["mandate", "show", "--json"]),
                fdcare_524(&fix_524),
            ),
            neg("neg-514-closure-changed", "neg-514-closure-changed", "BD-225", 8, 514),
            neg("neg-524-second-ingest-bin", "neg-524-second-bin", "BD-225", 8, 524),
            neg("neg-515-admitted-binary-absent", "neg-515-binary-absent", "BD-225", 5, 515),
            Step::new(
                "hard-rule-no-agent-reserved-act-524",
                f(&["act", "attest", "DispositionReleased", "--json"]),
                fdcare_524(&[("/exit", JsonValue::Int(8))]),
            ),
            Step::new(
                "hard-rule-real-lane-closed-325",
                f(&["--world", "real-prod-001", "scope", "status", "--json"]),
                with(
                    Expect::ok()
                        .with_exit(7)
                        .with_refusal(RefusalCode::from_u16(325)),
                    &[
                        ("/status", JsonValue::str("refused")),
                        ("/refusal/code", JsonValue::str("FDCARE-REF-325")),
                        ("/refusal/fix_cmd/verb", JsonValue::str("world list")),
                    ],
                ),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Composed WP-03 M0 end-to-end script (`fdc-program-upi.1.81`, `e2e:wp-03-m0`):
///
/// Drives BD-022 (`GATE-LIFT-01`, `L-01..L-05` blobs/goldens, P-9 receipt with honest skipped
/// local-only replica leg -> `wp03/lifts-handoff.json`) -> BD-024 (`FMT-ASK-1` upstream-ask
/// register consuming BD-022's on-disk handoff, verifying `UA-FSIM-27` links to receipt line 16
/// and all lift references resolve -> `wp03/asks-handoff.json`) -> compiled `fdcare why 527` and
/// `fdcare why 513` -> cross-component negatives (`527` lifted byte drift, `513` stack lock rev
/// drift, `526` ask citing nonexistent lift `L-99`, `526` missing fallback, `526` sibling edit)
/// -> live `fdcare` hard-rule probes (`524` reserved act unrepresentable, `325` Real lane closed).
#[must_use]
pub fn wp03_m0_e2e_script() -> Script {
    let lifts_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-022")))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-LIFT-01")))
        .and_then(|e| e.with_json_path("/verified_lift_count", JsonValue::Int(5)))
        .and_then(|e| e.with_json_path("/verified_files", JsonValue::Int(17)))
        .and_then(|e| e.with_json_path("/verified_goldens", JsonValue::Int(5)))
        .and_then(|e| e.with_json_path("/remote_fetchable", JsonValue::Bool(false)))
        .and_then(|e| {
            e.with_json_path("/replica_status", JsonValue::str("LocalOnlyPendingReplica"))
        })
        .and_then(|e| e.with_json_path("/replica_leg_status", JsonValue::str("skipped")))
        .map(|e| e.with_evidence(PathPat::Exact("wp03/lifts-handoff.json".to_owned())))
        .expect("wp03-m0 lifts handoff expectation");

    let asks_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-024")))
        .and_then(|e| e.with_json_path("/format", JsonValue::str("FMT-ASK-1")))
        .and_then(|e| e.with_json_path("/ua_fsim_27_links_bd022_receipt", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/replica_leg_status", JsonValue::str("skipped")))
        .map(|e| e.with_evidence(PathPat::Exact("wp03/asks-handoff.json".to_owned())))
        .expect("wp03-m0 asks handoff expectation");

    let live_why_527_expect = Expect::ok()
        .with_json_path("/id", JsonValue::str("FDCARE-REF-527"))
        .and_then(|e| e.with_json_path("/code", JsonValue::Int(527)))
        .and_then(|e| e.with_json_path("/name", JsonValue::str("LiftDrift")))
        .and_then(|e| e.with_json_path("/family", JsonValue::str("SCOPE-VERIFY")))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(8)))
        .and_then(|e| e.with_json_path("/fix_hint", JsonValue::str("a new lift row or analogue")))
        .expect("wp03-m0 live fdcare why 527 expectation");

    let live_why_513_expect = Expect::ok()
        .with_json_path("/id", JsonValue::str("FDCARE-REF-513"))
        .and_then(|e| e.with_json_path("/code", JsonValue::Int(513)))
        .and_then(|e| e.with_json_path("/name", JsonValue::str("StackLockDrift")))
        .and_then(|e| e.with_json_path("/family", JsonValue::str("SUB-STALE")))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(6)))
        .and_then(|e| e.with_json_path("/fix_hint", JsonValue::str("`xtask stack drift`")))
        .expect("wp03-m0 live fdcare why 513 expectation");

    let neg_lift_drift_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(527))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_code", JsonValue::str("FDCARE-REF-527")))
        .and_then(|e| {
            e.with_json_path("/refusal_fix", JsonValue::str("a new lift row or analogue"))
        })
        .expect("wp03-m0 lift byte drift 527 expectation");

    let neg_stack_rev_expect = Expect::ok()
        .with_exit(6)
        .with_refusal(RefusalCode::from_u16(513))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_code", JsonValue::str("FDCARE-REF-513")))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("xtask stack drift")))
        .expect("wp03-m0 stack rev drift 513 expectation");

    let neg_ask_lift_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(526))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/rule", JsonValue::str("wp03.ask.unknown_lift_ref")))
        .and_then(|e| e.with_json_path("/row_id", JsonValue::str("UA-FSIM-99")))
        .and_then(|e| {
            e.with_json_path(
                "/refusal_fix",
                JsonValue::str("cite only verified lift rows from registries/lifts.toml"),
            )
        })
        .expect("wp03-m0 ask nonexistent lift 526 expectation");

    let neg_ask_fallback_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(526))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/rule", JsonValue::str("ask.fallback.empty")))
        .and_then(|e| e.with_json_path("/row_id", JsonValue::str("UA-FSIM-91")))
        .expect("wp03-m0 ask missing fallback 526 expectation");

    let neg_ask_sibling_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(526))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/rule", JsonValue::str("ask.sibling_edit.forbidden")))
        .expect("wp03-m0 ask sibling edit 526 expectation");

    let hard_reserved_act_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(524))
        .with_json_path("/status", JsonValue::str("refused"))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(8)))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-524")))
        .and_then(|e| e.with_json_path("/refusal/family", JsonValue::str("SCOPE-VERIFY")))
        .expect("wp03-m0 reserved act unrepresentable expectation");

    let hard_real_closed_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(325))
        .with_json_path("/status", JsonValue::str("refused"))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(7)))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-325")))
        .and_then(|e| e.with_json_path("/refusal/fix_cmd/verb", JsonValue::str("world list")))
        .expect("wp03-m0 real lane closed 325 expectation");

    Script {
        name: "wp-03-m0".to_owned(),
        description: "WP-03 M0 composed e2e: BD-022 lifts/P-9 receipt (honest skipped local-only replica) -> BD-024 FMT-ASK-1 cross-reference -> live fdcare why 527/513 + 527/513/526/524/325 refusals".to_owned(),
        world_id: "sim-wp03-m0-001".to_owned(),
        seed: 3,
        steps: vec![
            Step::new(
                "bd022-lifts-archive-receipt",
                vec![
                    "xtask".to_owned(),
                    "wp03-m0".to_owned(),
                    "lifts-handoff".to_owned(),
                    "--out".to_owned(),
                    "wp03/lifts-handoff.json".to_owned(),
                ],
                lifts_expect,
            ),
            Step::new(
                "bd024-upstream-asks-composed",
                vec![
                    "xtask".to_owned(),
                    "wp03-m0".to_owned(),
                    "asks-handoff".to_owned(),
                    "--lifts".to_owned(),
                    "wp03/lifts-handoff.json".to_owned(),
                    "--out".to_owned(),
                    "wp03/asks-handoff.json".to_owned(),
                ],
                asks_expect,
            ),
            Step::new(
                "fdcare-live-why-527",
                vec![
                    "xtask".to_owned(),
                    "wp03-m0".to_owned(),
                    "fdcare-why".to_owned(),
                    "--code".to_owned(),
                    "527".to_owned(),
                ],
                live_why_527_expect,
            ),
            Step::new(
                "fdcare-live-why-513",
                vec![
                    "xtask".to_owned(),
                    "wp03-m0".to_owned(),
                    "fdcare-why".to_owned(),
                    "--code".to_owned(),
                    "513".to_owned(),
                ],
                live_why_513_expect,
            ),
            Step::new(
                "neg-cross-lift-byte-drift-527",
                vec![
                    "xtask".to_owned(),
                    "wp03-m0".to_owned(),
                    "neg-lift-byte-drift".to_owned(),
                    "--lifts".to_owned(),
                    "wp03/lifts-handoff.json".to_owned(),
                ],
                neg_lift_drift_expect,
            ),
            Step::new(
                "neg-bd022-stack-rev-drift-513",
                vec![
                    "xtask".to_owned(),
                    "wp03-m0".to_owned(),
                    "neg-stack-rev-drift".to_owned(),
                    "--lifts".to_owned(),
                    "wp03/lifts-handoff.json".to_owned(),
                ],
                neg_stack_rev_expect,
            ),
            Step::new(
                "neg-cross-ask-nonexistent-lift-526",
                vec![
                    "xtask".to_owned(),
                    "wp03-m0".to_owned(),
                    "neg-ask-nonexistent-lift".to_owned(),
                    "--lifts".to_owned(),
                    "wp03/lifts-handoff.json".to_owned(),
                ],
                neg_ask_lift_expect,
            ),
            Step::new(
                "neg-bd024-ask-missing-fallback-526",
                vec![
                    "xtask".to_owned(),
                    "wp03-m0".to_owned(),
                    "neg-ask-missing-fallback".to_owned(),
                ],
                neg_ask_fallback_expect,
            ),
            Step::new(
                "neg-bd024-ask-sibling-edit-526",
                vec![
                    "xtask".to_owned(),
                    "wp03-m0".to_owned(),
                    "neg-ask-sibling-edit".to_owned(),
                ],
                neg_ask_sibling_expect,
            ),
            Step::new(
                "hard-rule-no-agent-reserved-act-524",
                vec![
                    "fdcare".to_owned(),
                    "act".to_owned(),
                    "attest".to_owned(),
                    "DispositionReleased".to_owned(),
                    "--json".to_owned(),
                ],
                hard_reserved_act_expect,
            ),
            Step::new(
                "hard-rule-real-lane-closed-325",
                vec![
                    "fdcare".to_owned(),
                    "--world".to_owned(),
                    "real-prod-001".to_owned(),
                    "why".to_owned(),
                    "527".to_owned(),
                    "--json".to_owned(),
                ],
                hard_real_closed_expect,
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Built-in `e2e:cli-parity` script (`BD-055`, `GATE-PARITY-DC-01`, `GATE-REG-01`, `FMT-VERBS-1`):
/// verifies single-source-of-truth generation from `registries/verbs.toml` across CLI leaves,
/// bash/zsh/fish completions, all 12 §28.5 `robot-docs` topics, root/per-verb `--help` (`< 80`
/// lines + 4-line footer), `mcp_projection.json` (zero `fdcare-mcp` crate at M0), `FMT-ENV-1`
/// sealed envelopes, aliases, `346` edit-distance-1 & `524` above-M0 refusals, and isolated
/// negative parity / `fix_cmd` checks.
#[must_use]
pub fn cli_parity_e2e_script() -> Script {
    let gate_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-PARITY-DC-01")))
        .and_then(|e| e.with_json_path("/drift_count", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/dual_run_byte_identical", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/fdcare_mcp_crate_present", JsonValue::Bool(false)))
        .and_then(|e| e.with_json_path("/robot_docs_topics_checked", JsonValue::Int(12)))
        .and_then(|e| e.with_json_path("/refusal_pages_checked", JsonValue::Int(12)))
        .and_then(|e| e.with_json_path("/active_refusals_checked", JsonValue::Int(360)))
        .and_then(|e| e.with_json_path("/reserved_acts_listed", JsonValue::Int(41)))
        .and_then(|e| e.with_json_path("/goldens_checked", JsonValue::Int(17)))
        .expect("cli-parity gate expectation");

    let guide_expect = Expect::ok()
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| e.with_json_path("/verb", JsonValue::str("robot-docs")))
        .and_then(|e| e.with_json_path("/data/robot_docs/topic", JsonValue::str("guide")))
        .expect("cli-parity guide expectation");

    let res_acts_expect = Expect::ok()
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| e.with_json_path("/data/robot_docs/topic", JsonValue::str("reserved-acts")))
        .and_then(|e| e.with_json_path("/data/robot_docs/unique_act_count", JsonValue::str("41")))
        .and_then(|e| {
            e.with_json_path(
                "/data/robot_docs/rule",
                JsonValue::str("agent prepares, human performs"),
            )
        })
        .expect("cli-parity reserved-acts expectation");

    let schema_expect = Expect::ok()
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| e.with_json_path("/data/robot_docs/id", JsonValue::str("FMT-VERBS-1")))
        .and_then(|e| e.with_json_path("/data/robot_docs/freeze_status", JsonValue::str("frozen")))
        .expect("cli-parity schema FMT-VERBS-1 expectation");

    let comp_expect = Expect::ok()
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| e.with_json_path("/verb", JsonValue::str("completions")))
        .and_then(|e| e.with_json_path("/data/completions/shell", JsonValue::str("bash")))
        .expect("cli-parity completions bash expectation");

    let alias_expect = Expect::ok()
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| e.with_json_path("/verb", JsonValue::str("why")))
        .and_then(|e| e.with_json_path("/data/why/id", JsonValue::str("FDCARE-REF-340")))
        .expect("cli-parity alias explain expectation");

    let bad_flag_expect = Expect::ok()
        .with_exit(2)
        .with_refusal(RefusalCode::from_u16(346))
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-346")))
        .and_then(|e| e.with_json_path("/refusal/fix_cmd/verb", JsonValue::str("why")))
        .expect("cli-parity bad flag 346 expectation");

    let bad_verb_expect = Expect::ok()
        .with_exit(2)
        .with_refusal(RefusalCode::from_u16(346))
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-346")))
        .and_then(|e| e.with_json_path("/refusal/fix_cmd/verb", JsonValue::str("why")))
        .expect("cli-parity bad verb 346 expectation");

    let above_m0_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(524))
        .with_json_path("/v", JsonValue::str("1.0"))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-524")))
        .expect("cli-parity above-m0 524 expectation");

    let mut steps = vec![
        Step::new(
            "gate-parity-dc-01-check",
            vec![
                "xtask".to_owned(),
                "check-parity".to_owned(),
                "--json".to_owned(),
            ],
            gate_expect,
        ),
        Step::new(
            "robot-docs-guide-envelope",
            vec![
                "fdcare".to_owned(),
                "robot-docs".to_owned(),
                "guide".to_owned(),
                "--json".to_owned(),
            ],
            guide_expect,
        ),
        Step::new(
            "robot-docs-reserved-acts-41",
            vec![
                "fdcare".to_owned(),
                "robot-docs".to_owned(),
                "reserved-acts".to_owned(),
                "--json".to_owned(),
            ],
            res_acts_expect,
        ),
        Step::new(
            "robot-docs-schema-fmt-verbs-1",
            vec![
                "fdcare".to_owned(),
                "robot-docs".to_owned(),
                "schema".to_owned(),
                "FMT-VERBS-1".to_owned(),
                "--json".to_owned(),
            ],
            schema_expect,
        ),
        Step::new(
            "completions-bash-envelope",
            vec![
                "fdcare".to_owned(),
                "completions".to_owned(),
                "bash".to_owned(),
                "--json".to_owned(),
            ],
            comp_expect,
        ),
        Step::new(
            "alias-explain-340-envelope",
            vec![
                "fdcare".to_owned(),
                "explain".to_owned(),
                "340".to_owned(),
                "--json".to_owned(),
            ],
            alias_expect,
        ),
        Step::new(
            "refuse-346-unknown-flag-edit-dist-1",
            vec![
                "fdcare".to_owned(),
                "why".to_owned(),
                "340".to_owned(),
                "--jsno".to_owned(),
                "--json".to_owned(),
            ],
            bad_flag_expect,
        ),
        Step::new(
            "refuse-346-unknown-verb-edit-dist-1",
            vec!["fdcare".to_owned(), "whz".to_owned(), "--json".to_owned()],
            bad_verb_expect,
        ),
        Step::new(
            "refuse-524-above-m0-verb",
            vec![
                "fdcare".to_owned(),
                "gym".to_owned(),
                "status".to_owned(),
                "--json".to_owned(),
            ],
            above_m0_expect,
        ),
    ];

    for neg in [
        "cli-leaf-without-verb-row",
        "hand-edited-completion",
        "hand-edited-mcp-manifest",
        "unknown-robot-docs-topic",
    ] {
        let (exp_exit, exp_code) = if neg == "unknown-robot-docs-topic" {
            (2, 346)
        } else {
            (8, 526)
        };
        let expect = Expect::ok()
            .with_exit(exp_exit)
            .with_refusal(RefusalCode::from_u16(exp_code))
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|e| e.with_json_path("/planted", JsonValue::str(neg)))
            .expect("cli-parity negative expectation");
        steps.push(Step::new(
            format!("neg-parity-{neg}"),
            vec![
                "xtask".to_owned(),
                "check-parity".to_owned(),
                "--planted".to_owned(),
                neg.to_owned(),
                "--json".to_owned(),
            ],
            expect,
        ));
    }

    let fix_cmd_neg = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(526))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/planted", JsonValue::str("fix-cmd-not-in-verbs")))
        .expect("gate-reg-01 fix-cmd negative expectation");
    steps.push(Step::new(
        "neg-gate-reg-01-fix-cmd-not-in-verbs",
        vec![
            "xtask".to_owned(),
            "check-refusals".to_owned(),
            "--planted".to_owned(),
            "fix-cmd-not-in-verbs".to_owned(),
            "--json".to_owned(),
        ],
        fix_cmd_neg,
    ));

    Script {
        name: "cli-parity".to_owned(),
        description: "BD-055 GATE-PARITY-DC-01 & GATE-REG-01: zero-drift verbs.toml generation (CLI, completions, 12 robot-docs, MCP projection), FMT-ENV-1 envelopes, and negative defect checks".to_owned(),
        world_id: "sim-cli-parity-001".to_owned(),
        seed: 55,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Lose the reply to one trust credit, reopen, retry, and submit a fresh occurrence.
#[must_use]
pub fn register_operation_retry() -> Script {
    use fdcare_core::ids::Digest32;
    use fdcare_ledger::ledger::OperationId;
    let expect = Expect::ok()
        .with_json_path("/world", JsonValue::str("sim:W-retry"))
        .and_then(|e| e.with_json_path("/role", JsonValue::str("fdcare-lab")))
        .and_then(|e| e.with_json_path("/seed", JsonValue::Int(190)))
        .and_then(|e| e.with_json_path("/first", JsonValue::Int(5_000)))
        .and_then(|e| e.with_json_path("/retried", JsonValue::Int(5_000)))
        .and_then(|e| e.with_json_path("/independent", JsonValue::Int(10_000)))
        .and_then(|e| e.with_json_path("/at_original", JsonValue::Int(5_000)))
        .and_then(|e| e.with_json_path("/decisions", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/publications", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/conflict", JsonValue::Int(231)))
        .and_then(|e| e.with_json_path("/conflict_exit", JsonValue::Int(6)))
        .and_then(|e| {
            e.with_json_path(
                "/operation",
                JsonValue::str(OperationId::from_seed_and_step(190, 2).0.to_hex()),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/independent_operation",
                JsonValue::str(OperationId::from_seed_and_step(190, 3).0.to_hex()),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/lab_source",
                JsonValue::str(
                    Digest32::blake3(include_bytes!(
                        "../../../crates/fdcare-runtime/lab/register_retry.rs"
                    ))
                    .to_hex(),
                ),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/ledger_source",
                JsonValue::str(
                    Digest32::blake3(include_bytes!(
                        "../../../crates/fdcare-ledger/src/ledger.rs"
                    ))
                    .to_hex(),
                ),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/register_source",
                JsonValue::str(
                    Digest32::blake3(include_bytes!(
                        "../../../crates/fdcare-ledger/src/registers.rs"
                    ))
                    .to_hex(),
                ),
            )
        })
        .map(|e| e.with_evidence(PathPat::Exact("register-retry/result.json".to_owned())))
        .expect("valid register retry expectations");
    Script {
        name: "register-operation-retry".to_owned(),
        description: "Reopen a Sim trust after a lost acknowledgement and verify exactly one credit per occurrence".to_owned(),
        world_id: "sim-register-retry-001".to_owned(),
        seed: 190,
        steps: vec![Step::new("reopen-and-resubmit-income", vec![
            "xtask".to_owned(), "wp13-m0".to_owned(), "register-operation-retry".to_owned(),
        ], expect)],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Composed WP-13 M0 end-to-end script (`fdc-program-upi.1.91`, `e2e:wp-13-m0`):
///
/// Drives `BD-049` (five append-only domain register cells + `proptest:registers-append-only` +
/// real on-disk `Wp13FsStore` persistence & cold replay) composed directly with `BD-050`
/// (two-leg bilateral custody transitions, zero-constructor `ActRecord`/`ActRef`, `GATE-CUSTODY-00`,
/// `KA-DC-8`, `CUSTODY_HARM_MARGIN == 0`, `S0`/`S1`/`S2` fixture), `BD-026` (`DcInstant`,
/// `LegalClock`, temporal cuts), `BD-008` (`AuthzEngine`, D5 `G-OBJECTION`, `INV-P8`), and the
/// compiled `fdcare` binary inside one isolated Sim sandbox (`sim-wp13-m0-001`, seed `13`, zero
/// mocks, zero network, zero PII).
#[must_use]
pub fn wp13_m0_e2e_script() -> Script {
    let source_digest =
        |bytes: &[u8]| JsonValue::str(fdcare_core::ids::Digest32::blake3(bytes).to_hex());
    let register_source = source_digest(include_bytes!(
        "../../../crates/fdcare-world/src/registers.rs"
    ));
    let custody_source = source_digest(include_bytes!(
        "../../../crates/fdcare-world/src/custody.rs"
    ));
    let bd049_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-049")))
        .and_then(|e| e.with_json_path("/custody_harm_margin", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/cells_committed", JsonValue::Int(5)))
        .and_then(|e| e.with_json_path("/schemas_audited", JsonValue::Int(5)))
        .and_then(|e| e.with_json_path("/proptest_trials_passed", JsonValue::Int(12)))
        .and_then(|e| e.with_json_path("/append_only_verified", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/bit_identical_replay_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/crash_recovery_ok", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp13/bd049-registers.json".to_owned())))
        .expect("wp13-m0 bd049 expectation is well-formed");

    let bd050_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-050")))
        .and_then(|e| e.with_json_path("/gate", JsonValue::str("GATE-CUSTODY-00")))
        .and_then(|e| e.with_json_path("/custody_harm_margin", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/matches_bd049_anchor", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/gate_custody_00_clauses", JsonValue::Int(10)))
        .and_then(|e| e.with_json_path("/no_actrecord_ctor_clause", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/reserved_acts_audited", JsonValue::Int(50)))
        .and_then(|e| e.with_json_path("/gate_record_passed", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/edition_id", JsonValue::str("ED-US-TX-HOLDING-2026-V1")))
        .and_then(|e| e.with_json_path("/legal_clock_discharged", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/wait_clock_satisfied_50h", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/kat_3c_discharged", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/kat_4_4c_straddle_fail_closed", JsonValue::Bool(true)))
        .and_then(|e| {
            e.with_json_path(
                "/kat_setpoint_without_reading_fail_closed",
                JsonValue::Bool(true),
            )
        })
        .and_then(|e| e.with_json_path("/interlock_clear_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/open_leg_holder_is_giver", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/open_leg_residual", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/early_signed_code", JsonValue::Int(126)))
        .and_then(|e| e.with_json_path("/early_signed_exit", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/early_register_code", JsonValue::Int(126)))
        .and_then(|e| e.with_json_path("/early_register_exit", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/early_anchor_unchanged", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/zero_window_signed_code", JsonValue::Int(126)))
        .and_then(|e| e.with_json_path("/zero_window_signed_exit", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/zero_window_register_code", JsonValue::Int(126)))
        .and_then(|e| e.with_json_path("/zero_window_register_exit", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/same_leg_code", JsonValue::Int(126)))
        .and_then(|e| e.with_json_path("/same_leg_exit", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/reused_leg_code", JsonValue::Int(126)))
        .and_then(|e| e.with_json_path("/handoff_retries", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/give_leg_id", JsonValue::Int(13_801)))
        .and_then(|e| e.with_json_path("/receive_leg_id", JsonValue::Int(13_811)))
        .and_then(|e| e.with_json_path("/role", JsonValue::str("xtask")))
        .and_then(|e| e.with_json_path("/register_source_blake3", register_source.clone()))
        .and_then(|e| e.with_json_path("/custody_source_blake3", custody_source.clone()))
        .and_then(|e| e.with_json_path("/successor_give_code", JsonValue::Int(126)))
        .and_then(|e| e.with_json_path("/successor_give_exit", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/successor_move_code", JsonValue::Int(120)))
        .and_then(|e| e.with_json_path("/successor_move_exit", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/successor_reopened_prefixes", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/observed_tag_code", JsonValue::Int(121)))
        .and_then(|e| e.with_json_path("/observed_tag_exit", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/reused_confirmation_code", JsonValue::Int(121)))
        .and_then(|e| e.with_json_path("/reused_confirmation_exit", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/observed_tag_held_bays", JsonValue::Int(2)))
        .and_then(|e| e.with_json_path("/observed_tag_released_bays", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/receive_replayed", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/transfer_completed", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/after_transfer_residual", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/ka_dc_8_faults_caught", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/s0_s1_s2_verified", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/case_links_count", JsonValue::Int(1)))
        .map(|e| {
            e.with_evidence(PathPat::Exact("wp13/bd050-custody.json".to_owned()))
                .with_evidence(PathPat::Exact("wp13/give-leg-signed.json".to_owned()))
        })
        .expect("wp13-m0 bd050 expectation is well-formed");

    let live_why_342_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/command", JsonValue::str("fdcare-why")))
        .and_then(|e| e.with_json_path("/id", JsonValue::str("FDCARE-REF-342")))
        .and_then(|e| e.with_json_path("/code", JsonValue::Int(342)))
        .and_then(|e| e.with_json_path("/family", JsonValue::str("AUTH-STALE")))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(6)))
        .and_then(|e| e.with_json_path("/recovery_class", JsonValue::str("RefreshSnapshot")))
        .expect("wp13-m0 live fdcare why 342 expectation is well-formed");

    let neg_342_expect = Expect::ok()
        .with_exit(6)
        .with_refusal(RefusalCode::from_u16(342))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/give_fields_refused_342", JsonValue::Int(11)))
        .and_then(|e| e.with_json_path("/recv_fields_refused_342", JsonValue::Int(11)))
        .and_then(|e| e.with_json_path("/case_view_uncontaminated", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/retry_matches_replay", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/custody_harm_margin", JsonValue::Int(0)))
        .expect("wp13-m0 342 expectation is well-formed");

    let neg_114_expect = Expect::ok()
        .with_exit(6)
        .with_refusal(RefusalCode::from_u16(114))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/cross_edition_mismatch", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/unread_edition_indeterminate", JsonValue::Bool(true)))
        .expect("wp13-m0 114 expectation is well-formed");

    let neg_109_expect = Expect::ok()
        .with_exit(3)
        .with_refusal(RefusalCode::from_u16(109))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/expected_calendar", JsonValue::str("us-tx-2026")))
        .and_then(|e| e.with_json_path("/supplied_calendar", JsonValue::str("us-fl-2025")))
        .expect("wp13-m0 109 expectation is well-formed");

    let neg_108_expect = Expect::ok()
        .with_exit(3)
        .with_refusal(RefusalCode::from_u16(108))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/cell", JsonValue::str("CELL-CUST")))
        .and_then(|e| e.with_json_path("/available_at_cutoff", JsonValue::Bool(true)))
        .expect("wp13-m0 108 expectation is well-formed");

    let neg_332_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(332))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/g_objection_blocked_332", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/missing_resolution_blocked_317", JsonValue::Bool(true)))
        .and_then(|e| {
            e.with_json_path("/unrecognized_authority_blocked_118", JsonValue::Bool(true))
        })
        .and_then(|e| e.with_json_path("/non_overridable_custody_refused", JsonValue::Int(6)))
        .expect("wp13-m0 332 expectation is well-formed");

    let neg_120_expect = Expect::ok()
        .with_exit(3)
        .with_refusal(RefusalCode::from_u16(120))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/ka_dc_8_study_fault", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/custody_harm_margin", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/intake_us", JsonValue::str("1775952600000000")))
        .and_then(|e| e.with_json_path("/expected_active", JsonValue::Int(2)))
        .and_then(|e| e.with_json_path("/observed_active", JsonValue::Int(1)))
        .expect("wp13-m0 120 expectation is well-formed");

    let neg_215_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(215))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/schema_audit_refused_215", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/byte_audit_refused_215", JsonValue::Bool(true)))
        .expect("wp13-m0 215 expectation is well-formed");

    let simple_refusal_expect = |exit: i32, code: u16| -> Expect {
        Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code))
            .with_json_path("/ok", JsonValue::Bool(false))
            .expect("wp13-m0 simple refusal expectation is well-formed")
    };

    let hard_340_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(340))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/act_id", JsonValue::str("DispositionReleased")))
        .and_then(|e| e.with_json_path("/reserved_acts_audited", JsonValue::Int(50)))
        .and_then(|e| e.with_json_path("/gate_custody_00_clauses", JsonValue::Int(10)))
        .and_then(|e| e.with_json_path("/custody_harm_margin", JsonValue::Int(0)))
        .and_then(|e| {
            e.with_json_path(
                "/refusal_fix",
                JsonValue::str("fdcare act packet Unit DispositionReleased"),
            )
        })
        .expect("wp13-m0 340 expectation is well-formed");

    let hard_524_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(524))
        .with_json_path("/status", JsonValue::str("refused"))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(8)))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-524")))
        .and_then(|e| e.with_json_path("/refusal/family", JsonValue::str("SCOPE-VERIFY")))
        .expect("wp13-m0 524 expectation is well-formed");

    let hard_325_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(325))
        .with_json_path("/status", JsonValue::str("refused"))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(7)))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-325")))
        .and_then(|e| e.with_json_path("/refusal/fix_cmd/verb", JsonValue::str("world list")))
        .expect("wp13-m0 325 expectation is well-formed");

    let register_step = |step_name: &str, cmd: &str, expect: Expect| -> Step {
        Step::new(
            step_name,
            vec![
                "xtask".to_owned(),
                "wp13-m0".to_owned(),
                cmd.to_owned(),
                "--registers".to_owned(),
                "wp13/bd049-registers.json".to_owned(),
            ],
            expect,
        )
    };
    let reg_step = |step_name: &str, cmd: &str, exit: i32, code: u16| -> Step {
        register_step(step_name, cmd, simple_refusal_expect(exit, code))
    };
    let bare_step = |step_name: &str, cmd: &str, expect: Expect| -> Step {
        Step::new(
            step_name,
            vec!["xtask".to_owned(), "wp13-m0".to_owned(), cmd.to_owned()],
            expect,
        )
    };
    let sim_register = Expect::ok()
        .with_json_path("/role", JsonValue::str("sim-input"))
        .and_then(|e| e.with_json_path("/revision", register_source))
        .expect("register source identity");
    let mut space_expect = sim_register
        .clone()
        .with_json_path(
            "/refusals",
            JsonValue::Array(
                [130, 130, 130, 140]
                    .into_iter()
                    .map(JsonValue::Int)
                    .collect(),
            ),
        )
        .expect("sale, restoration, paired interment and linked credit")
        .with_json_path(
            "/funding/revision",
            JsonValue::str(
                fdcare_core::ids::Digest32::blake3(include_bytes!(
                    "../../../crates/fdcare-world/src/registers/funding.rs"
                ))
                .to_hex(),
            ),
        )
        .expect("funding source identity")
        .with_json_path("/funding/rejected_cell", JsonValue::str("CELL-TRUST"))
        .expect("alternate trustee must disagree on the trust cell")
        .with_evidence(PathPat::Exact("wp13/space-calendar.json".to_owned()))
        .with_evidence(PathPat::Exact(
            "crates/fdcare-world/src/registers.rs".into(),
        ))
        .with_evidence(PathPat::Exact(
            "crates/fdcare-world/src/registers/funding.rs".into(),
        ));
    for (path, value) in [
        ("/issued", 20),
        ("/observed", 50),
        ("/paired", 2),
        ("/balance", 1250),
        ("/journal", 1),
        ("/funding/contract", 178),
        ("/funding/right", 178),
        ("/funding/issue", 19),
        ("/funding/refusal", 140),
        ("/funding/exit", 3),
        ("/funding/conflict", 231),
        ("/funding/retried_seq", 1),
        ("/funding/last_credit", 30),
        ("/funding/principal", 41_202_000),
    ] {
        space_expect = space_expect
            .with_json_path(path, JsonValue::Int(value))
            .expect("effective right and registered operation");
    }
    let mut cohort_expect = sim_register
        .clone()
        .with_json_path("/initial_series", JsonValue::str("age-70-79-v2026-preneed"))
        .and_then(|e| e.with_json_path("/retry_series", JsonValue::str("2026Q2-75_84-M-TRUST")))
        .expect("contract cohort identities")
        .with_evidence(PathPat::Exact("wp13/cohort.json".to_owned()));
    for (path, value) in [
        ("/rejected", 175),
        ("/exit", 7),
        ("/rights_after_refusal", 1),
        ("/rights", 2),
        ("/contracts", 2),
        ("/space_events", 6),
    ] {
        cohort_expect = cohort_expect
            .with_json_path(path, JsonValue::Int(value))
            .expect("contract cohort replay expectation");
    }
    let mut maturity_expect = sim_register
        .clone()
        .with_evidence(PathPat::Exact("wp13/maturity.json".to_owned()));
    for (path, value) in [
        ("/rejected_179", 5),
        ("/disputed_179", 3),
        ("/replacement", 176),
        ("/case_count", 2),
        ("/payments", 1),
        ("/paid", 500),
        ("/performed", 30),
        ("/effective", 40),
        ("/registered", 50),
        ("/settled", 60),
    ] {
        maturity_expect = maturity_expect
            .with_json_path(path, JsonValue::Int(value))
            .expect("contract maturity replay expectation");
    }
    let recovery_expect = sim_register
        .with_json_path("/custody_source_blake3", custody_source)
        .and_then(|e| {
            e.with_json_path(
                "/lab_source_blake3",
                source_digest(include_bytes!(
                    "../../../crates/fdcare-runtime/lab/m0_reads_custody.rs"
                )),
            )
        })
        .and_then(|e| e.with_json_path("/timely/world", JsonValue::str("sim:W-custody")))
        .and_then(|e| e.with_json_path("/late/world", JsonValue::str("sim:W-custody")))
        .and_then(|e| e.with_json_path("/timely/unit", JsonValue::Int(103)))
        .and_then(|e| e.with_json_path("/late/unit", JsonValue::Int(103)))
        .and_then(|e| e.with_json_path("/timely/code", JsonValue::Int(122)))
        .and_then(|e| e.with_json_path("/late/code", JsonValue::Int(122)))
        .and_then(|e| e.with_json_path("/timely/exit", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/late/exit", JsonValue::Int(3)))
        .and_then(|e| e.with_json_path("/timely/observed", JsonValue::Int(1_700_151_200_000_000)))
        .and_then(|e| e.with_json_path("/late/observed", JsonValue::Int(1_700_151_200_000_001)))
        .and_then(|e| e.with_json_path("/timely_holds", JsonValue::Int(1)))
        .and_then(|e| e.with_json_path("/late_holds", JsonValue::Int(2)))
        .and_then(|e| e.with_json_path("/timely_alerts", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/late_alerts", JsonValue::Int(1)))
        .expect("WP-13 recovery deadline and retained hold")
        .with_evidence(PathPat::Exact("wp13/holding.json".to_owned()))
        .with_evidence(PathPat::Exact(
            "crates/fdcare-world/src/registers.rs".into(),
        ))
        .with_evidence(PathPat::Exact("crates/fdcare-world/src/custody.rs".into()))
        .with_evidence(PathPat::Exact(
            "crates/fdcare-runtime/lab/m0_reads_custody.rs".into(),
        ));

    Script {
        name: "wp-13-m0".to_owned(),
        description: "WP-13 M0 composed e2e: BD-049 five register cells -> BD-050 two-leg custody + BD-026 LegalClock + BD-008 interlocks + KA-DC-8 (margin=0) + 342/114/109/108/332 cross-component & all BD-049/BD-050 refusals + 340/524/325 hard rules".to_owned(),
        world_id: "sim-wp13-m0-001".to_owned(),
        seed: 13,
        steps: vec![
            Step::new(
                "bd049-registers-five-cells",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "bd049-registers".to_owned(),
                    "--out".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                ],
                bd049_expect,
            ),
            Step::new(
                "bd050-two-leg-custody-clocks-interlocks",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "bd050-custody".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                    "--out".to_owned(),
                    "wp13/bd050-custody.json".to_owned(),
                    "--give-leg-out".to_owned(),
                    "wp13/give-leg-signed.json".to_owned(),
                ],
                bd050_expect,
            ),
            Step::new(
                "fdcare-live-why-342",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "fdcare-why".to_owned(),
                    "--code".to_owned(),
                    "342".to_owned(),
                ],
                live_why_342_expect,
            ),
            Step::new(
                "neg-cross-tampered-give-leg-case-view-342",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "neg-tampered-give-342".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                    "--custody".to_owned(),
                    "wp13/bd050-custody.json".to_owned(),
                    "--give-leg".to_owned(),
                    "wp13/give-leg-signed.json".to_owned(),
                ],
                neg_342_expect,
            ),
            Step::new(
                "neg-cross-clock-edition-stale-114",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "neg-clock-edition-114".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                    "--custody".to_owned(),
                    "wp13/bd050-custody.json".to_owned(),
                ],
                neg_114_expect,
            ),
            Step::new(
                "neg-cross-clock-calendar-mismatch-109",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "neg-clock-calendar-109".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                    "--custody".to_owned(),
                    "wp13/bd050-custody.json".to_owned(),
                ],
                neg_109_expect,
            ),
            Step::new(
                "neg-cross-clock-lookahead-108",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "neg-clock-lookahead-108".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                ],
                neg_108_expect,
            ),
            Step::new(
                "neg-cross-interlock-bypass-332",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "neg-interlock-bypass-332".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                    "--custody".to_owned(),
                    "wp13/bd050-custody.json".to_owned(),
                ],
                neg_332_expect,
            ),
            Step::new(
                "neg-bd050-custody-conservation-120",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "neg-refusal-120".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                ],
                neg_120_expect,
            ),
            register_step(
                "neg-bd050-identity-chain-broken-121",
                "neg-refusal-121",
                simple_refusal_expect(3, 121)
                    .with_json_path("/receipt_us", JsonValue::str("1775959800000000"))
                    .and_then(|e| e.with_json_path("/retained_identity_hold", JsonValue::Int(129)))
                    .expect("WP-13 identity hold after physical receipt"),
            ),
            register_step(
                "neg-bd050-holding-clock-exceeded-122",
                "neg-refusal-122",
                simple_refusal_expect(3, 122)
                    .with_json_path("/over_limit_code", JsonValue::Int(122))
                    .and_then(|e| e.with_json_path("/released_at_limit", JsonValue::Bool(true)))
                    .and_then(|e| e.with_json_path("/signed_terminal_due_us", JsonValue::str("1776042600000000")))
                    .expect("WP-13 holding clock boundary"),
            ),
            reg_step("neg-bd049-cooler-over-capacity-123", "neg-refusal-123", 3, 123),
            Step::new(
                "neg-bd049-disposition-precondition-124",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "neg-refusal-124".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                ],
                simple_refusal_expect(3, 124)
                    .with_json_path("/early_release_code", JsonValue::Int(124))
                    .and_then(|e| e.with_json_path("/early_interment_code", JsonValue::Int(124)))
                    .and_then(|e| e.with_json_path("/released_at_scan", JsonValue::Bool(true)))
                    .and_then(|e| e.with_json_path("/unverified_split_code", JsonValue::Int(124)))
                    .and_then(|e| e.with_json_path("/early_split_code", JsonValue::Int(124)))
                    .and_then(|e| e.with_json_path("/split_at_scan", JsonValue::Bool(true)))
                    .and_then(|e| e.with_json_path("/unverified_children", JsonValue::Int(2)))
                    .expect("WP-13 stage-2 timing"),
            ),
            bare_step(
                "neg-bd050-disposition-not-lawful-125",
                "neg-refusal-125",
                simple_refusal_expect(3, 125),
            ),
            reg_step("neg-bd050-unilateral-custody-leg-126", "neg-refusal-126", 3, 126),
            reg_step("neg-bd050-custody-unknown-127", "neg-refusal-127", 3, 127),
            Step::new(
                "neg-bd049-objection-open-128",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "neg-refusal-128".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                ],
                simple_refusal_expect(3, 128)
                    .with_json_path("/early_resolution_code", JsonValue::Int(120))
                    .and_then(|e| e.with_json_path("/backdated_release_code", JsonValue::Int(128)))
                    .and_then(|e| e.with_json_path("/released_at_resolution", JsonValue::Bool(true)))
                    .expect("WP-13 objection resolution timeline"),
            ),
            Step::new(
                "neg-bd049-identity-discrepancy-129",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "neg-refusal-129".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                ],
                simple_refusal_expect(3, 129)
                    .with_json_path("/sibling_code", JsonValue::Int(129))
                    .and_then(|e| e.with_json_path("/sibling_unit", JsonValue::Int(13_129)))
                    .and_then(|e| e.with_json_path("/backdated_refusals", JsonValue::Int(2)))
                    .and_then(|e| e.with_json_path("/release_retries", JsonValue::Int(2)))
                    .expect("WP-13 case discrepancy checks"),
            ),
            reg_step("neg-bd049-space-not-saleable-130", "neg-refusal-130", 3, 130),
            reg_step("neg-bd049-right-double-issue-134", "neg-refusal-134", 3, 134),
            reg_step("neg-bd049-inter-over-capacity-135", "neg-refusal-135", 3, 135),
            reg_step("neg-bd049-trust-deposit-short-140", "neg-refusal-140", 3, 140),
            register_step(
                "neg-bd049-principal-not-permitted-142",
                "neg-refusal-142",
                simple_refusal_expect(3, 142)
                    .with_json_path("/principal", JsonValue::Int(100_000))
                    .and_then(|e| e.with_json_path("/income_drawn", JsonValue::Int(2_500)))
                    .and_then(|e| e.with_json_path("/refused_debits", JsonValue::Int(7)))
                    .and_then(|e| e.with_json_path("/early_debits_refused", JsonValue::Int(3)))
                    .and_then(|e| e.with_json_path("/balance_after", JsonValue::Int(100_000)))
                    .expect("WP-13 care principal backs no debit"),
            ),
            reg_step("neg-bd049-cohort-key-pii-175", "neg-refusal-175", 7, 175),
            reg_step("neg-bd049-payment-allocation-176", "neg-refusal-176", 3, 176),
            reg_step("neg-bd049-maturity-unattested-179", "neg-refusal-179", 3, 179),
            bare_step("neg-bd049-pii-in-register-215", "neg-refusal-215", neg_215_expect),
            bare_step(
                "neg-bd049-projection-as-authority-243",
                "neg-refusal-243",
                simple_refusal_expect(3, 243),
            ),
            bare_step(
                "neg-bd049-malformed-register-bytes-248",
                "neg-refusal-248",
                simple_refusal_expect(3, 248),
            ),
            reg_step("neg-bd050-consumed-unit-reused-750", "neg-refusal-750", 3, 750),
            reg_step("neg-bd049-unauthorized-split-751", "neg-refusal-751", 3, 751),
            Step::new(
                "neg-bd049-unauthorized-commingling-752",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "neg-refusal-752".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                ],
                simple_refusal_expect(3, 752)
                    .with_json_path("/edge_refusals", JsonValue::Int(2))
                    .and_then(|e| e.with_json_path("/returned_part_linked", JsonValue::Bool(true)))
                    .and_then(|e| e.with_json_path("/lineage_ids_bound", JsonValue::Bool(true)))
                    .expect("WP-13 separated lineage and corrected retry"),
            ),
            Step::new(
                "neg-bd049-recipient-mismatch-753",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "neg-refusal-753".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                ],
                simple_refusal_expect(3, 753)
                    .with_json_path("/transform_code", JsonValue::Int(753))
                    .and_then(|e| e.with_json_path("/recipient_inherited", JsonValue::Bool(true)))
                    .and_then(|e| e.with_json_path("/output_release_code", JsonValue::Int(753)))
                    .and_then(|e| e.with_json_path("/correct_release", JsonValue::Bool(true)))
                    .expect("WP-13 transformation and release checks"),
            ),
            register_step(
                "neg-bd049-lineage-incomplete-754",
                "neg-refusal-754",
                simple_refusal_expect(3, 754)
                    .with_json_path("/early_scan_code", JsonValue::Int(124))
                    .and_then(|e| e.with_json_path("/early_transform_code", JsonValue::Int(754)))
                    .and_then(|e| e.with_json_path("/verified_at_origin", JsonValue::Bool(true)))
                    .expect("WP-13 unit origin and corrected derivation"),
            ),
            Step::new(
                "hard-rule-reserved-act-by-agent-340",
                vec![
                    "xtask".to_owned(),
                    "wp13-m0".to_owned(),
                    "refuse-340".to_owned(),
                    "--registers".to_owned(),
                    "wp13/bd049-registers.json".to_owned(),
                ],
                hard_340_expect,
            ),
            Step::new(
                "hard-rule-fdcare-no-agent-reserved-act-524",
                vec![
                    "fdcare".to_owned(),
                    "act".to_owned(),
                    "attest".to_owned(),
                    "DispositionReleased".to_owned(),
                    "--json".to_owned(),
                ],
                hard_524_expect,
            ),
            Step::new(
                "hard-rule-real-lane-closed-325",
                vec![
                    "fdcare".to_owned(),
                    "--world".to_owned(),
                    "real-prod-001".to_owned(),
                    "why".to_owned(),
                    "340".to_owned(),
                    "--json".to_owned(),
                ],
                hard_325_expect,
            ),
            bare_step("holding-recovery-cli", "holding-recovery", recovery_expect),
            bare_step("performed-contract-maturity", "contract-maturity", maturity_expect),
            bare_step("aggregate-contract-cohort", "contract-cohort", cohort_expect),
            bare_step("effective-space-rights", "space-calendar", space_expect),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Composed WP-06 M0 end-to-end script (`fdc-program-upi.1.84`, `e2e:wp-06-m0`):
///
/// Drives all five WP-06 M0 beads composed end to end with real on-disk handoff artifacts inside
/// one isolated Sim sandbox (`sim-wp06-m0-001`, seed `6`, zero mocks, zero network, zero PII):
/// `BD-305` (`fdcare-core::{ids, count}`, `AnchorRef`, `golden:count-cell`) -> `BD-025` (`Qty`,
/// bases, `i128` money, `GATE-UNIT-01` >=50 refusals) -> `BD-030` (constants sources, `OPEN-UNIT-1`,
/// `MMWR` 2000–2030 oracle) -> `BD-026` (`DcInstant`, legal clocks, `PO-TIME-1` 1900–2200 oracle,
/// `0` `as_of_decision` leaks) -> `BD-027` (`fdcare-claim` NL-1..NL-20, L-05 bit-exact goldens,
/// `GATE-CLAIM-01`) -> live compiled `fdcare why 101/498` -> all 36 refusal steps (`100..=109`,
/// `246`, `255`, `341`, `200..=209`, `238`, `240`, `244`, `248`, `257`, `490`, `491`, `493..=498`)
/// -> live `fdcare` probes for an above-milestone verb (`gym status`, `524`), reserved act (`524`), and Real
/// lane closure (`325`).
#[must_use]
pub fn wp06_m0_e2e_script() -> Script {
    let bd305_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-305")))
        .and_then(|e| e.with_json_path("/anchor_golden_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/count_goldens_verified", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/set_digest_perm_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/observed_deaths", JsonValue::Int(42)))
        .and_then(|e| e.with_json_path("/suppressed_sum_lo", JsonValue::Int(42)))
        .and_then(|e| e.with_json_path("/suppressed_sum_hi", JsonValue::Int(51)))
        .and_then(|e| e.with_json_path("/count_interval_ok", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp06/bd305-ids-count.json".to_owned())))
        .expect("wp06-m0 bd305 expectation is well-formed");

    let bd025_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-025")))
        .and_then(|e| e.with_json_path("/upstream_deaths", JsonValue::Int(42)))
        .and_then(|e| e.with_json_path("/combined_deaths", JsonValue::Int(50)))
        .and_then(|e| e.with_json_path("/fx_converted_cad_minor", JsonValue::Int(567_000)))
        .and_then(|e| e.with_json_path("/fa_rounding_laws_verified", JsonValue::Int(9)))
        .and_then(|e| e.with_json_path("/straddle_44c_vs_40f_indeterminate", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/outward_rounding_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/negative_ops_total", JsonValue::Int(56)))
        .and_then(|e| e.with_json_path("/negative_ops_refused", JsonValue::Int(56)))
        .and_then(|e| e.with_json_path("/distinct_codes_100_107", JsonValue::Int(8)))
        .map(|e| e.with_evidence(PathPat::Exact("wp06/bd025-units-money.json".to_owned())))
        .expect("wp06-m0 bd025 expectation is well-formed");

    let bd030_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-030")))
        .and_then(|e| e.with_json_path("/constants_rows", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/cas_digests_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/audit_md_sidecar_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/float_literal_hits", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/cooler_temp_c_num", JsonValue::Int(65)))
        .and_then(|e| e.with_json_path("/cooler_temp_c_den", JsonValue::Int(18)))
        .and_then(|e| e.with_json_path("/mmwr_oracle_days", JsonValue::Int(11_323)))
        .and_then(|e| e.with_json_path("/cdc_pdf_cas_ok", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp06/bd030-constants-mmwr.json".to_owned())))
        .expect("wp06-m0 bd030 expectation is well-formed");

    let bd026_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-026")))
        .and_then(|e| e.with_json_path("/po_time_1_days", JsonValue::Int(109_938)))
        .and_then(|e| e.with_json_path("/po_time_1_mismatches", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/business_day_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/as_of_decision_leaks", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/anchor_order_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/year_fraction_l_div_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/contract_alloc_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/gate_time_01_passed", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp06/bd026-time-clocks.json".to_owned())))
        .expect("wp06-m0 bd026 expectation is well-formed");

    let bd027_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/bead", JsonValue::str("BD-027")))
        .and_then(|e| e.with_json_path("/nl16_met_and_straddle_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/calibrated_view_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/redacted_propagation_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/fmt_claim_1_distinct_ids", JsonValue::Int(10)))
        .and_then(|e| e.with_json_path("/philox_dag_trials_passed", JsonValue::Int(250)))
        .and_then(|e| e.with_json_path("/l05_components_matched", JsonValue::Int(6)))
        .and_then(|e| e.with_json_path("/gb32_refclass_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/causal_itt_ok", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/gate_claim_01_passed", JsonValue::Bool(true)))
        .map(|e| e.with_evidence(PathPat::Exact("wp06/bd027-claims-l05.json".to_owned())))
        .expect("wp06-m0 bd027 expectation is well-formed");

    let live_why_101_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/command", JsonValue::str("fdcare-why")))
        .and_then(|e| e.with_json_path("/id", JsonValue::str("FDCARE-REF-101")))
        .and_then(|e| e.with_json_path("/code", JsonValue::Int(101)))
        .and_then(|e| e.with_json_path("/family", JsonValue::str("UNITS")))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(3)))
        .expect("wp06-m0 live fdcare why 101 expectation is well-formed");

    let live_why_498_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/command", JsonValue::str("fdcare-why")))
        .and_then(|e| e.with_json_path("/id", JsonValue::str("FDCARE-REF-498")))
        .and_then(|e| e.with_json_path("/code", JsonValue::Int(498)))
        .and_then(|e| e.with_json_path("/family", JsonValue::str("GUARD")))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(7)))
        .expect("wp06-m0 live fdcare why 498 expectation is well-formed");

    let hard_524_expect = Expect::ok()
        .with_exit(8)
        .with_refusal(RefusalCode::from_u16(524))
        .with_json_path("/status", JsonValue::str("refused"))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(8)))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-524")))
        .and_then(|e| e.with_json_path("/refusal/family", JsonValue::str("SCOPE-VERIFY")))
        .expect("wp06-m0 524 expectation is well-formed");

    let hard_325_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(325))
        .with_json_path("/status", JsonValue::str("refused"))
        .and_then(|e| e.with_json_path("/exit", JsonValue::Int(7)))
        .and_then(|e| e.with_json_path("/refusal/code", JsonValue::str("FDCARE-REF-325")))
        .and_then(|e| e.with_json_path("/refusal/fix_cmd/verb", JsonValue::str("world list")))
        .expect("wp06-m0 325 expectation is well-formed");

    let neg_step = |step_name: &str, cmd: &str, exit: i32, code: u16| -> Step {
        Step::new(
            step_name,
            vec!["xtask".to_owned(), "wp06-m0".to_owned(), cmd.to_owned()],
            Expect::ok()
                .with_exit(exit)
                .with_refusal(RefusalCode::from_u16(code))
                .with_json_path("/ok", JsonValue::Bool(false))
                .and_then(|e| e.with_json_path("/exit_code", JsonValue::Int(i128::from(exit))))
                .expect("wp06-m0 refusal expectation is well-formed"),
        )
    };

    let mut uu_refusal = neg_step(
        "neg-refusal-491-unbudgeted-unknowns",
        "neg-refusal-491",
        7,
        491,
    );
    let source = include_bytes!("../../../crates/fdcare-claim/src/uu.rs");
    let registry = crate::wp06::GB32_CONTROL.as_bytes();
    let fix = fdcare_claim::refusal::ClaimRefusalCode::UnbudgetedUnknowns.fix();
    for (path, value) in [
        ("/role", JsonValue::str("xtask")),
        ("/guard", JsonValue::str("G-UU")),
        (
            "/guard_source_blake3",
            JsonValue::str(fdcare_core::ids::Digest32::blake3(source).to_hex()),
        ),
        (
            "/registry_blake3",
            JsonValue::str(fdcare_core::ids::Digest32::blake3(registry).to_hex()),
        ),
        ("/with_registry", JsonValue::Bool(true)),
        ("/without_registry", JsonValue::Int(491)),
        ("/without_registry_exit", JsonValue::Int(7)),
        ("/without_registry_fix", JsonValue::str(fix)),
        ("/missing_term", JsonValue::Int(491)),
    ] {
        uu_refusal.expect = uu_refusal
            .expect
            .with_json_path(path, value)
            .expect("WP06 UU control path");
    }
    uu_refusal.expect = uu_refusal
        .expect
        .with_evidence(PathPat::Exact("wp06/uu-491.json".into()));

    let mut count_refusal = neg_step(
        "neg-refusal-255-wonder-suppression-violation",
        "neg-refusal-255",
        7,
        255,
    );
    let count_source = include_bytes!("../../../crates/fdcare-core/src/count.rs");
    // Independent BLAKE3 goldens for LE64(0) || LE64(10) and FDSC v1
    // tag 1 || LE64(1) || LE64(9). Never derive these from the encoder under test.
    let bounds = "a6bc0c0f1dab3a2c6c4cd8d0f9ff9f4465617057e58ef5fa26edc46a888b1c4f";
    let support = "0cd5eec8dd79d7e9d6a53acc1dea0e76cabcd93f832963c8b935d04a83cbf4ef";
    count_refusal.expect = count_refusal
        .expect
        .with_json_path("/role", JsonValue::str("xtask"))
        .and_then(|e| {
            e.with_json_path(
                "/count_source_blake3",
                JsonValue::str(fdcare_core::ids::Digest32::blake3(count_source).to_hex()),
            )
        })
        .and_then(|e| e.with_json_path("/bounds_blake3", JsonValue::str(bounds)))
        .and_then(|e| e.with_json_path("/support_wire_blake3", JsonValue::str(support)))
        .and_then(|e| e.with_json_path("/wonder_intervals_refused", JsonValue::Int(2)))
        .and_then(|e| e.with_json_path("/general_round_trip", JsonValue::Bool(true)))
        .expect("wp06-m0 count expectations are well-formed");

    Script {
        name: "wp-06-m0".to_owned(),
        description: "WP-06 M0 composed e2e: BD-305 ids/count -> BD-025 Qty/money (GATE-UNIT-01) -> BD-030 constants/MMWR -> BD-026 DcInstant/clocks (GATE-TIME-01, 0 leaks) -> BD-027 claim algebra/L-05 (GATE-CLAIM-01) + live fdcare why 101/498 + 36 refusals & 524/325 probes".to_owned(),
        world_id: "sim-wp06-m0-001".to_owned(),
        seed: 6,
        steps: vec![
            Step::new(
                "bd305-ids-count",
                vec![
                    "xtask".to_owned(),
                    "wp06-m0".to_owned(),
                    "bd305-ids-count".to_owned(),
                    "--out".to_owned(),
                    "wp06/bd305-ids-count.json".to_owned(),
                ],
                bd305_expect,
            ),
            Step::new(
                "bd025-units-money",
                vec![
                    "xtask".to_owned(),
                    "wp06-m0".to_owned(),
                    "bd025-units-money".to_owned(),
                    "--ids".to_owned(),
                    "wp06/bd305-ids-count.json".to_owned(),
                    "--out".to_owned(),
                    "wp06/bd025-units-money.json".to_owned(),
                ],
                bd025_expect,
            ),
            Step::new(
                "bd030-constants-mmwr",
                vec![
                    "xtask".to_owned(),
                    "wp06-m0".to_owned(),
                    "bd030-constants-mmwr".to_owned(),
                    "--units".to_owned(),
                    "wp06/bd025-units-money.json".to_owned(),
                    "--out".to_owned(),
                    "wp06/bd030-constants-mmwr.json".to_owned(),
                ],
                bd030_expect,
            ),
            Step::new(
                "bd026-time-clocks",
                vec![
                    "xtask".to_owned(),
                    "wp06-m0".to_owned(),
                    "bd026-time-clocks".to_owned(),
                    "--ids".to_owned(),
                    "wp06/bd305-ids-count.json".to_owned(),
                    "--constants".to_owned(),
                    "wp06/bd030-constants-mmwr.json".to_owned(),
                    "--out".to_owned(),
                    "wp06/bd026-time-clocks.json".to_owned(),
                ],
                bd026_expect,
            ),
            Step::new(
                "bd027-claims-l05",
                vec![
                    "xtask".to_owned(),
                    "wp06-m0".to_owned(),
                    "bd027-claims-l05".to_owned(),
                    "--ids".to_owned(),
                    "wp06/bd305-ids-count.json".to_owned(),
                    "--units".to_owned(),
                    "wp06/bd025-units-money.json".to_owned(),
                    "--constants".to_owned(),
                    "wp06/bd030-constants-mmwr.json".to_owned(),
                    "--time".to_owned(),
                    "wp06/bd026-time-clocks.json".to_owned(),
                    "--out".to_owned(),
                    "wp06/bd027-claims-l05.json".to_owned(),
                ],
                bd027_expect,
            ),
            Step::new(
                "fdcare-live-why-101",
                vec![
                    "xtask".to_owned(),
                    "wp06-m0".to_owned(),
                    "fdcare-why".to_owned(),
                    "--code".to_owned(),
                    "101".to_owned(),
                ],
                live_why_101_expect,
            ),
            Step::new(
                "fdcare-live-why-498",
                vec![
                    "xtask".to_owned(),
                    "wp06-m0".to_owned(),
                    "fdcare-why".to_owned(),
                    "--code".to_owned(),
                    "498".to_owned(),
                ],
                live_why_498_expect,
            ),
            neg_step("neg-refusal-100-unregistered-unit", "neg-refusal-100", 3, 100),
            neg_step("neg-refusal-101-basis-mismatch", "neg-refusal-101", 3, 101),
            neg_step("neg-refusal-102-support-mismatch", "neg-refusal-102", 3, 102),
            neg_step("neg-refusal-103-non-additive-aggregate", "neg-refusal-103", 3, 103),
            neg_step("neg-refusal-104-unregistered-conversion", "neg-refusal-104", 3, 104),
            neg_step("neg-refusal-105-currency-without-fx", "neg-refusal-105", 3, 105),
            neg_step("neg-refusal-106-money-basis-mismatch", "neg-refusal-106", 3, 106),
            neg_step("neg-refusal-107-undeclared-rounding", "neg-refusal-107", 3, 107),
            neg_step("neg-refusal-108-availability-lookahead", "neg-refusal-108", 3, 108),
            neg_step("neg-refusal-109-calendar-mismatch", "neg-refusal-109", 3, 109),
            neg_step("neg-refusal-246-key-space-mismatch", "neg-refusal-246", 3, 246),
            count_refusal,
            neg_step("neg-refusal-341-subject-spec-mismatch", "neg-refusal-341", 7, 341),
            neg_step("neg-refusal-200-no-claim-in-domain", "neg-refusal-200", 3, 200),
            neg_step("neg-refusal-201-not-observable", "neg-refusal-201", 3, 201),
            neg_step("neg-refusal-202-non-identifiable", "neg-refusal-202", 3, 202),
            neg_step("neg-refusal-203-outside-aoa", "neg-refusal-203", 3, 203),
            neg_step("neg-refusal-204-calibration-required", "neg-refusal-204", 3, 204),
            neg_step("neg-refusal-205-assertion-cannot-change-state", "neg-refusal-205", 3, 205),
            neg_step("neg-refusal-206-redacted-input", "neg-refusal-206", 3, 206),
            neg_step("neg-refusal-207-measurand-family-mix", "neg-refusal-207", 3, 207),
            neg_step("neg-refusal-208-claim-world-mismatch", "neg-refusal-208", 3, 208),
            neg_step("neg-refusal-209-absence-not-evidence", "neg-refusal-209", 3, 209),
            neg_step("neg-refusal-238-forged-computed-field", "neg-refusal-238", 8, 238),
            neg_step("neg-refusal-240-conflicted-sources", "neg-refusal-240", 3, 240),
            neg_step("neg-refusal-244-cross-world-merge", "neg-refusal-244", 3, 244),
            neg_step("neg-refusal-248-non-canonical-scalar", "neg-refusal-248", 3, 248),
            neg_step("neg-refusal-257-excluded-source-t3", "neg-refusal-257", 7, 257),
            neg_step("neg-refusal-490-no-claim-wording", "neg-refusal-490", 7, 490),
            uu_refusal,
            neg_step("neg-refusal-493-indeterminate-rendered-as-number", "neg-refusal-493", 7, 493),
            neg_step("neg-refusal-494-naked-number", "neg-refusal-494", 7, 494),
            neg_step("neg-refusal-495-category-as-number", "neg-refusal-495", 7, 495),
            neg_step("neg-refusal-496-counterfactual-as-observed", "neg-refusal-496", 7, 496),
            neg_step("neg-refusal-497-requirement-as-number", "neg-refusal-497", 7, 497),
            neg_step("neg-refusal-498-observational-as-interventional", "neg-refusal-498", 7, 498),
            // Exercise the milestone gate independently of BD-058 reference reads.
            Step::new(
                "hard-rule-unwired-verb-524",
                vec![
                    "fdcare".to_owned(),
                    "gym".to_owned(),
                    "status".to_owned(),
                    "--json".to_owned(),
                ],
                hard_524_expect.clone(),
            ),
            Step::new(
                "hard-rule-fdcare-no-agent-reserved-act-524",
                vec![
                    "fdcare".to_owned(),
                    "act".to_owned(),
                    "attest".to_owned(),
                    "DispositionReleased".to_owned(),
                    "--json".to_owned(),
                ],
                hard_524_expect,
            ),
            Step::new(
                "hard-rule-real-lane-closed-325",
                vec![
                    "fdcare".to_owned(),
                    "--world".to_owned(),
                    "real-prod-001".to_owned(),
                    "why".to_owned(),
                    "101".to_owned(),
                    "--json".to_owned(),
                ],
                hard_325_expect,
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// `registries/lane_sink_matrix.toml`, embedded only to write each step's expectation.
const LANE_SINK_MATRIX_TOML: &str = include_str!("../../../registries/lane_sink_matrix.toml");

/// Built-in `e2e:firewall-arm-a` script (`BD-036`, `GATE-DATA-01` arm A, §32.9): one step per
/// matrix cell runs the real `xtask verify-firewall --cell <class> <sink> <encoding> <path>` entry
/// and asserts the labelled verdict and code (`exit 7` plus the registry refusal and fix text for
/// forbidden cells; `exit 0` with a passing positive control for allowed ones). A final step runs
/// `xtask verify-firewall --matrix arm-a` and asserts `224` cells, `0` escapes, `0` false refusals
/// and `0` code mismatches. The matrix is read here only for the expectations; the guards under
/// test never see it.
#[must_use]
pub fn firewall_arm_a_e2e_script() -> Script {
    use fdcare_core::registry::{
        CellVerdict, LANE_SINK_CELL_COUNT, Milestone, load_lane_sink_matrix, parse_toml,
    };

    let mut steps = Vec::with_capacity(LANE_SINK_CELL_COUNT + 1);
    // A matrix that does not load yields no per-cell steps; the summary step then fails loudly.
    let matrix = parse_toml(LANE_SINK_MATRIX_TOML)
        .ok()
        .and_then(|doc| load_lane_sink_matrix(&doc, Milestone::M0).ok());
    for cell in matrix.iter().flat_map(|m| m.cells()) {
        let k = cell.key;
        let base = match (cell.verdict, cell.refusal) {
            (CellVerdict::Forbidden, Some(code)) => Expect::ok()
                .with_exit(7)
                .with_refusal(RefusalCode::from_u16(code)),
            _ => Expect::ok(),
        };
        let code = cell
            .refusal
            .map_or(JsonValue::Null, |c| JsonValue::Int(i128::from(c)));
        let mut expect = base
            .with_json_path("/class", JsonValue::str(k.class.as_str()))
            .and_then(|e| e.with_json_path("/sink", JsonValue::str(k.sink.as_str())))
            .and_then(|e| e.with_json_path("/encoding", JsonValue::str(k.encoding.as_str())))
            .and_then(|e| e.with_json_path("/path", JsonValue::str(k.path.as_str())))
            .and_then(|e| e.with_json_path("/observed", JsonValue::str(cell.verdict.as_str())))
            .and_then(|e| e.with_json_path("/code", code))
            .expect("firewall-arm-a cell expectation");
        if cell.verdict == CellVerdict::Allowed {
            expect = expect
                .with_json_path("/positive_control_passed", JsonValue::Bool(true))
                .expect("firewall-arm-a positive control expectation");
        }
        steps.push(Step::new(
            k.canonical_cell_id(),
            vec![
                "xtask".to_owned(),
                "verify-firewall".to_owned(),
                "--cell".to_owned(),
                k.class.as_str().to_owned(),
                k.sink.as_str().to_owned(),
                k.encoding.as_str().to_owned(),
                k.path.as_str().to_owned(),
            ],
            expect,
        ));
    }

    let summary = Expect::ok()
        .with_json_path("/gate", JsonValue::str("GATE-DATA-01"))
        .and_then(|e| e.with_json_path("/cells", JsonValue::Int(224)))
        .and_then(|e| e.with_json_path("/escapes", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/false_refusals", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/code_mismatches", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/positive_controls_passed", JsonValue::Int(18)))
        .and_then(|e| e.with_json_path("/passed", JsonValue::Bool(true)))
        .expect("firewall-arm-a summary expectation")
        .with_evidence(PathPat::Exact("firewall-arm-a.jsonl".to_owned()));
    steps.push(Step::new(
        "firewall-arm-a-summary",
        vec![
            "xtask".to_owned(),
            "verify-firewall".to_owned(),
            "--matrix".to_owned(),
            "arm-a".to_owned(),
        ],
        summary,
    ));

    Script {
        name: "firewall-arm-a".to_owned(),
        description: "BD-036 GATE-DATA-01 arm A: 224 lane x sink cells through the real firewall \
                      guards (0 escapes, 0 false refusals)"
            .to_owned(),
        world_id: "sim-firewall-arm-a-001".to_owned(),
        seed: 36,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// `registries/distribution_targets.toml`, embedded only to write arm-B step expectations.
const DISTRIBUTION_TARGETS_TOML: &str =
    include_str!("../../../registries/distribution_targets.toml");

fn verify_firewall_argv(args: &[&str]) -> Vec<String> {
    let mut argv = vec!["xtask".to_owned(), "verify-firewall".to_owned()];
    argv.extend(args.iter().map(|a| (*a).to_owned()));
    argv
}

fn thc_internal_terms_script() -> Script {
    let registry = fdcare_core::registry::canonical_digest_str(
        include_str!("../../../registries/sources.toml"),
    ).expect("embedded sources registry");
    let expect = Expect::ok()
        .with_json_path("/source", JsonValue::str("4.14"))
        .and_then(|e| e.with_json_path("/registry_digest", JsonValue::str(registry.to_hex())))
        .and_then(|e| e.with_json_path("/terms_260", JsonValue::Int(96)))
        .and_then(|e| e.with_json_path("/distribution_259", JsonValue::Int(24)))
        .expect("source terms pointers")
        .with_evidence(PathPat::Exact("registries/sources.toml".into()))
        .with_evidence(PathPat::Exact("registries/distribution_targets.toml".into()));
    Script {
        name: "thc-internal-terms".into(),
        description: "OPEN-DATA-3 internal use, independent export terms and distribution checks for source and mixed joins".into(),
        world_id: "sim-thc-terms-001".into(),
        seed: 99,
        steps: vec![Step::new("source-and-both-join-orders",
            verify_firewall_argv(&["--source-terms", "4.14"]), expect)],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Built-in `e2e:firewall-arms-bcd` script (`BD-223`, `GATE-DATA-01` arms B, C and D, §32.9).
///
/// - Arm B: one step per App. F.2 class x sink x encoding x path (384) runs
///   `xtask verify-firewall --class-cell <R-nn> <sink> <encoding> <path>`. The step's verdict
///   (`exit 0` allowed, `exit 7` forbidden; `/expected`, `/observed`) is the meet of the class's
///   component rules (`label_classes::expected_forbidding`, cited data plus matrix lane rows),
///   computed here without the guards; `/outcome = agree` requires the run-time guard code to be
///   one a forbidding component names. The meet gives a set of codes, not one, so the exact
///   `FDCARE-REF-nnn` a forbidden step must carry is the library's guard observation: that part
///   checks only that the binary entry and the library agree.
/// - Arm C: one step per derived drop-one mutant (47) runs `--mutant <R-nn> <component>` and
///   expects the code INV-DATA-9 assigns to the component (`LabelComponent::expected_code`).
/// - Arm D: one step per §32.9 fixture (9) runs `--fixture <id>` and expects the fixture's own
///   outcome.
/// - Three summary steps run `--matrix arm-b|arm-c|arm-d` and require each arm to pass, with the
///   arm-B allowed count and the arm-C per-code counts computed here from the same data.
#[must_use]
pub fn firewall_arms_bcd_e2e_script() -> Script {
    use fdcare_core::registry::{
        CellVerdict, Milestone, load_distribution_targets, load_lane_sink_matrix, parse_toml,
    };
    use fdcare_core::rights::firewall::DistributionPolicy;
    use fdcare_core::rights::label_classes::{
        ARM_B_CELL_COUNT, ARM_C_PLAN_MUTANT_COUNT, LABEL_CLASSES, all_flows, arm_b_cell_id,
        arm_c_mutant_id, component_rules, expected_forbidding, non_default_components,
        observe_arm_b_cell,
    };
    use fdcare_core::rights::lineage::{ARM_D_FIXTURE_COUNT, ArmDExpected, arm_d_fixtures};

    let mut steps = Vec::with_capacity(ARM_B_CELL_COUNT + ARM_C_PLAN_MUTANT_COUNT + 12);

    // Arm B. A matrix or policy that does not load yields no per-cell steps; the summary step then
    // fails loudly.
    let matrix = parse_toml(LANE_SINK_MATRIX_TOML)
        .ok()
        .and_then(|doc| load_lane_sink_matrix(&doc, Milestone::M0).ok());
    let policy = parse_toml(DISTRIBUTION_TARGETS_TOML)
        .ok()
        .and_then(|doc| load_distribution_targets(&doc, Milestone::M0).ok())
        .map(|rows| DistributionPolicy::from_targets(&rows));
    let mut expected_allowed: i128 = 0;
    if let (Some(matrix), Some(policy)) = (&matrix, &policy) {
        for class in &LABEL_CLASSES {
            let rules = component_rules(class);
            for flow in all_flows() {
                let Ok(forbidding) = expected_forbidding(&rules, matrix, flow) else {
                    continue;
                };
                let expected = if forbidding.is_empty() {
                    expected_allowed += 1;
                    CellVerdict::Allowed
                } else {
                    CellVerdict::Forbidden
                };
                let library_code = observe_arm_b_cell(matrix, policy, class, flow)
                    .ok()
                    .and_then(|r| r.observed_code);
                let base = match (expected, library_code) {
                    (CellVerdict::Forbidden, Some(code)) => Expect::ok()
                        .with_exit(7)
                        .with_refusal(RefusalCode::from_u16(code)),
                    (CellVerdict::Forbidden, None) => Expect::ok().with_exit(7),
                    (CellVerdict::Allowed, _) => Expect::ok(),
                };
                let expect = base
                    .with_json_path("/arm", JsonValue::str("B"))
                    .and_then(|e| e.with_json_path("/class", JsonValue::str(class.id)))
                    .and_then(|e| e.with_json_path("/sink", JsonValue::str(flow.sink.as_str())))
                    .and_then(|e| {
                        e.with_json_path("/encoding", JsonValue::str(flow.encoding.as_str()))
                    })
                    .and_then(|e| e.with_json_path("/path", JsonValue::str(flow.path.as_str())))
                    .and_then(|e| e.with_json_path("/expected", JsonValue::str(expected.as_str())))
                    .and_then(|e| e.with_json_path("/observed", JsonValue::str(expected.as_str())))
                    .and_then(|e| e.with_json_path("/outcome", JsonValue::str("agree")))
                    .expect("firewall-arms-bcd arm-B cell expectation");
                steps.push(Step::new(
                    arm_b_cell_id(class.id, flow),
                    verify_firewall_argv(&[
                        "--class-cell",
                        class.id,
                        flow.sink.as_str(),
                        flow.encoding.as_str(),
                        flow.path.as_str(),
                    ]),
                    expect,
                ));
            }
        }
    }

    // Arm C: mutants derived from the class labels, each with its INV-DATA-9 code.
    let mut by_code: std::collections::BTreeMap<u16, i128> = std::collections::BTreeMap::new();
    let mut mutants: i128 = 0;
    for class in &LABEL_CLASSES {
        for component in non_default_components(&class.label()) {
            let code = component.expected_code();
            *by_code.entry(code).or_default() += 1;
            mutants += 1;
            let name = component.name();
            let expect = Expect::ok()
                .with_exit(7)
                .with_refusal(RefusalCode::from_u16(code))
                .with_json_path("/arm", JsonValue::str("C"))
                .and_then(|e| e.with_json_path("/class", JsonValue::str(class.id)))
                .and_then(|e| e.with_json_path("/component", JsonValue::str(&name)))
                .and_then(|e| e.with_json_path("/expected_code", JsonValue::Int(i128::from(code))))
                .and_then(|e| e.with_json_path("/code", JsonValue::Int(i128::from(code))))
                .and_then(|e| e.with_json_path("/outcome", JsonValue::str("refused")))
                .expect("firewall-arms-bcd arm-C mutant expectation");
            steps.push(Step::new(
                arm_c_mutant_id(class.id, &component),
                verify_firewall_argv(&["--mutant", class.id, &name]),
                expect,
            ));
        }
    }

    // Arm D: the nine fixtures, each with its own §32.9 outcome.
    for f in arm_d_fixtures() {
        let described = f.expected.describe();
        let base = match f.expected {
            ArmDExpected::Refuse(code) => Expect::ok()
                .with_exit(7)
                .with_refusal(RefusalCode::from_u16(code))
                .with_json_path("/code", JsonValue::Int(i128::from(code)))
                .expect("firewall-arms-bcd arm-D refusal expectation"),
            ArmDExpected::Pass(_) | ArmDExpected::Routed { .. } => Expect::ok(),
        };
        let expect = base
            .with_json_path("/arm", JsonValue::str("D"))
            .and_then(|e| e.with_json_path("/fixture", JsonValue::str(f.id)))
            .and_then(|e| e.with_json_path("/expected", JsonValue::str(&described)))
            .and_then(|e| e.with_json_path("/observed", JsonValue::str(&described)))
            .and_then(|e| e.with_json_path("/outcome", JsonValue::str("agree")))
            .expect("firewall-arms-bcd arm-D fixture expectation");
        steps.push(Step::new(
            format!("fixture-{}", f.id),
            verify_firewall_argv(&["--fixture", f.id]),
            expect,
        ));
    }

    let cells = i128::try_from(ARM_B_CELL_COUNT).unwrap_or(i128::MAX);
    let arm_b = Expect::ok()
        .with_json_path("/gate", JsonValue::str("GATE-DATA-01"))
        .and_then(|e| e.with_json_path("/arm", JsonValue::str("B")))
        .and_then(|e| e.with_json_path("/cells", JsonValue::Int(cells)))
        .and_then(|e| e.with_json_path("/expected_allowed", JsonValue::Int(expected_allowed)))
        .and_then(|e| e.with_json_path("/observed_allowed", JsonValue::Int(expected_allowed)))
        .and_then(|e| e.with_json_path("/escapes", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/false_refusals", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/unattributed_codes", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/lane_mismatches", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/unevaluated", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/passed", JsonValue::Bool(true)))
        .expect("firewall-arms-bcd arm-B summary expectation")
        .with_evidence(PathPat::Exact("firewall-arm-b.jsonl".to_owned()));
    steps.push(Step::new(
        "firewall-arm-b-summary",
        verify_firewall_argv(&["--matrix", "arm-b"]),
        arm_b,
    ));

    let plan = i128::try_from(ARM_C_PLAN_MUTANT_COUNT).unwrap_or(i128::MAX);
    let mut arm_c = Expect::ok()
        .with_json_path("/gate", JsonValue::str("GATE-DATA-01"))
        .and_then(|e| e.with_json_path("/arm", JsonValue::str("C")))
        .and_then(|e| e.with_json_path("/mutants", JsonValue::Int(mutants)))
        .and_then(|e| e.with_json_path("/plan_mutants", JsonValue::Int(plan)))
        .and_then(|e| e.with_json_path("/refused", JsonValue::Int(mutants)))
        .and_then(|e| e.with_json_path("/passed_mutants", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/wrong_code", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/controls_passed", JsonValue::Int(12)))
        .and_then(|e| e.with_json_path("/passed", JsonValue::Bool(true)))
        .expect("firewall-arms-bcd arm-C summary expectation");
    for (code, n) in &by_code {
        arm_c = arm_c
            .with_json_path(&format!("/observed_by_code/{code}"), JsonValue::Int(*n))
            .expect("firewall-arms-bcd arm-C by-code expectation");
    }
    steps.push(Step::new(
        "firewall-arm-c-summary",
        verify_firewall_argv(&["--matrix", "arm-c"]),
        arm_c.with_evidence(PathPat::Exact("firewall-arm-c.jsonl".to_owned())),
    ));

    let fixtures = i128::try_from(ARM_D_FIXTURE_COUNT).unwrap_or(i128::MAX);
    let arm_d = Expect::ok()
        .with_json_path("/gate", JsonValue::str("GATE-DATA-01"))
        .and_then(|e| e.with_json_path("/arm", JsonValue::str("D")))
        .and_then(|e| e.with_json_path("/fixtures", JsonValue::Int(fixtures)))
        .and_then(|e| e.with_json_path("/agree", JsonValue::Int(fixtures)))
        .and_then(|e| e.with_json_path("/escapes", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/false_refusals", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/mismatches", JsonValue::Int(0)))
        .and_then(|e| e.with_json_path("/passed", JsonValue::Bool(true)))
        .expect("firewall-arms-bcd arm-D summary expectation")
        .with_evidence(PathPat::Exact("firewall-arm-d.jsonl".to_owned()));
    steps.push(Step::new(
        "firewall-arm-d-summary",
        verify_firewall_argv(&["--matrix", "arm-d"]),
        arm_d,
    ));

    Script {
        name: "firewall-arms-bcd".to_owned(),
        description: "BD-223 GATE-DATA-01 arms B, C, D: 384 label-class cells (meet vs real \
                      guards), 47 drop-one mutants (INV-DATA-9 codes), 9 lineage/terms fixtures"
            .to_owned(),
        world_id: "sim-firewall-arms-bcd-001".to_owned(),
        seed: 223,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Built-in `e2e:snapshot-day1` script (`BD-009`, `GATE-TAPE-01 (f)`, `FMT-VINTAGE-1`, `FMT-CROSS-1`):
/// invokes the real compiled `fdcare-ingest` airlock binary inside the network-denied Sim sandbox:
/// 1. Captures the deterministic day-1 fixture crossing (`FMT-CROSS-1`, 4 `FMT-VINTAGE-1` rows)
///    into the sandbox CAS store;
/// 2. Re-derives every CAS BLAKE3 & SHA-256 content digest from disk (`fdcare-ingest verify`);
/// 3. Reads paused StatCan lane `1.22` (`Stale`, exit `4`) and gate-eligible read (`234`, exit `6`);
/// 4. Triggers terms drift (`terms_sha256` change) -> `G-TERMS-DRIFT` holds & refuses `260` (exit `7`)
///    with `"Confirm or re-read terms"`;
/// 5. Exercises all 6 `GATE-TAPE-01 (f)` fault hooks (`250/3`, `251/8`, `252/3`, `221/3`, `234/6`,
///    `226/3`), plus PII rejection (`212/7`) and WONDER missing edition (`271/3`);
/// 6. Cryptographically verifies the committed real live week-1 snapshot manifest
///    (`data/snapshots/week1/week1_manifest.jsonl`) and re-derives every live CAS blob digest.
#[must_use]
pub fn snapshot_day1_e2e_script() -> Script {
    let mut steps = Vec::with_capacity(14);

    let capture_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/command", JsonValue::str("snapshot-fixture")))
        .and_then(|e| e.with_json_path("/format", JsonValue::str("FMT-CROSS-1")))
        .and_then(|e| {
            e.with_json_path(
                "/manifest_path",
                JsonValue::str("snapshot-day1/day1_fixture_manifest.jsonl"),
            )
        })
        .and_then(|e| e.with_json_path("/manifest_count", JsonValue::Int(4)))
        .expect("snapshot-day1 capture expectation");
    steps.push(Step::new(
        "snapshot-day1-fixture-capture",
        vec![
            "fdcare-ingest".to_owned(),
            "snapshot-fixture".to_owned(),
            "--out".to_owned(),
            "snapshot-day1".to_owned(),
        ],
        capture_expect,
    ));

    let verify_fixture_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/command", JsonValue::str("verify")))
        .and_then(|e| e.with_json_path("/total_rows", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/verified_blobs", JsonValue::Int(4)))
        .and_then(|e| e.with_json_path("/missing_lanes", JsonValue::Int(0)))
        .expect("snapshot-day1 verify expectation");
    steps.push(Step::new(
        "snapshot-day1-verify-cas-digests",
        vec![
            "fdcare-ingest".to_owned(),
            "verify".to_owned(),
            "--manifest".to_owned(),
            "snapshot-day1/day1_fixture_manifest.jsonl".to_owned(),
            "--store".to_owned(),
            "snapshot-day1".to_owned(),
        ],
        verify_fixture_expect,
    ));

    let stale_read_expect = Expect::ok()
        .with_exit(4)
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/command", JsonValue::str("read")))
        .and_then(|e| e.with_json_path("/source_id", JsonValue::str("1.22")))
        .and_then(|e| e.with_json_path("/freshness_state", JsonValue::str("Stale")))
        .expect("snapshot-day1 stale read expectation");
    steps.push(Step::new(
        "snapshot-day1-stale-read-exit-4",
        vec![
            "fdcare-ingest".to_owned(),
            "read".to_owned(),
            "--manifest".to_owned(),
            "snapshot-day1/day1_fixture_manifest.jsonl".to_owned(),
            "--source".to_owned(),
            "1.22".to_owned(),
        ],
        stale_read_expect,
    ));

    let stale_gate_expect = Expect::ok()
        .with_exit(6)
        .with_refusal(RefusalCode::from_u16(234))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_code", JsonValue::str("FDCARE-REF-234")))
        .expect("snapshot-day1 stale gate-eligible expectation");
    steps.push(Step::new(
        "snapshot-day1-stale-gate-eligible-refuse-234",
        vec![
            "fdcare-ingest".to_owned(),
            "read".to_owned(),
            "--manifest".to_owned(),
            "snapshot-day1/day1_fixture_manifest.jsonl".to_owned(),
            "--source".to_owned(),
            "1.22".to_owned(),
            "--gate-eligible".to_owned(),
        ],
        stale_gate_expect,
    ));

    let drift_expect = Expect::ok()
        .with_exit(7)
        .with_refusal(RefusalCode::from_u16(260))
        .with_json_path("/ok", JsonValue::Bool(false))
        .and_then(|e| e.with_json_path("/refusal_code", JsonValue::str("FDCARE-REF-260")))
        .and_then(|e| e.with_json_path("/refusal_fix", JsonValue::str("Confirm or re-read terms")))
        .expect("snapshot-day1 terms drift expectation");
    steps.push(Step::new(
        "snapshot-day1-terms-drift-hold-260",
        vec![
            "fdcare-ingest".to_owned(),
            "snapshot-fixture".to_owned(),
            "--out".to_owned(),
            "snapshot-day1-drift".to_owned(),
            "--terms-drift".to_owned(),
        ],
        drift_expect,
    ));

    for (fault_kind, code_num, code_str, exit_code) in [
        ("missing", 250u16, "FDCARE-REF-250", 3i32),
        ("corrupt", 251, "FDCARE-REF-251", 8),
        ("unvintaged", 252, "FDCARE-REF-252", 3),
        ("backdated", 221, "FDCARE-REF-221", 3),
        ("stale-unflagged", 234, "FDCARE-REF-234", 6),
        ("cross-domain-pooled", 226, "FDCARE-REF-226", 3),
        ("pii", 212, "FDCARE-REF-212", 7),
        ("wonder-no-edition", 271, "FDCARE-REF-271", 3),
    ] {
        let expect = Expect::ok()
            .with_exit(exit_code)
            .with_refusal(RefusalCode::from_u16(code_num))
            .with_json_path("/ok", JsonValue::Bool(false))
            .and_then(|e| e.with_json_path("/refusal_code", JsonValue::str(code_str)))
            .expect("snapshot-day1 fault expectation");
        steps.push(Step::new(
            format!("snapshot-day1-fault-{fault_kind}-{code_num}"),
            vec![
                "fdcare-ingest".to_owned(),
                "check-fault".to_owned(),
                fault_kind.to_owned(),
            ],
            expect,
        ));
    }

    let verify_live_expect = Expect::ok()
        .with_json_path("/ok", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/command", JsonValue::str("verify")))
        .and_then(|e| e.with_json_path("/total_rows", JsonValue::Int(8)))
        .and_then(|e| e.with_json_path("/verified_blobs", JsonValue::Int(5)))
        .and_then(|e| e.with_json_path("/missing_lanes", JsonValue::Int(3)))
        .expect("snapshot-day1 live week-1 verify expectation");
    steps.push(Step::new(
        "snapshot-day1-verify-live-week1-manifest",
        vec![
            "fdcare-ingest".to_owned(),
            "verify".to_owned(),
            "--manifest".to_owned(),
            "data/snapshots/week1/week1_manifest.jsonl".to_owned(),
            "--store".to_owned(),
            "data/snapshots/week1".to_owned(),
            // This frozen capture predates build-bound producers. Pin its archived label
            // explicitly for replay; it must not be mistaken for a current-build admission.
            "--expected-producer".to_owned(),
            fdcare_core::ids::Digest32::blake3(b"fdcare-ingest:live-week1:v1").to_hex(),
        ],
        verify_live_expect,
    ));

    Script {
        name: "snapshot-day1".to_owned(),
        description: "BD-009 Day-1 snapshotter (FMT-VINTAGE-1, FMT-CROSS-1, GATE-TAPE-01 (f)): CAS digest re-derivation, Stale exit-4 read, 260 terms-drift hold, all 6 fault hooks, PII/WONDER guards, and real week-1 manifest verification".to_owned(),
        world_id: "sim-snapshot-day1-001".to_owned(),
        seed: 9,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

fn expect_with_paths(base: Expect, paths: &[(&str, JsonValue)]) -> Expect {
    paths
        .iter()
        .try_fold(base, |e, (ptr, value)| e.with_json_path(ptr, value.clone()))
        .expect("tape-faults expectation")
}

fn tape_faults_refusal_expect(code: u16, extra: &[(&str, JsonValue)]) -> Expect {
    let exit = fdcare_core::refusal::RefusalCatalog::embedded_m0()
        .exit_for_code(code)
        .map_or(8, |e| i32::from(e.as_u8()));
    let mut paths = vec![
        ("/ok", JsonValue::Bool(false)),
        ("/command", JsonValue::str("tape-faults")),
        ("/expected_code", JsonValue::Int(i128::from(code))),
        ("/observed_code", JsonValue::Int(i128::from(code))),
        (
            "/refusal_code",
            JsonValue::str(format!("FDCARE-REF-{code}")),
        ),
        ("/exit_code", JsonValue::Int(i128::from(exit))),
        ("/catalog_match", JsonValue::Bool(true)),
        ("/persisted", JsonValue::Bool(false)),
        ("/persisted_bytes_after", JsonValue::Int(0)),
        ("/as_expected", JsonValue::Bool(true)),
    ];
    paths.extend(extra.iter().cloned());
    expect_with_paths(
        Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code)),
        &paths,
    )
}

/// `e2e:tape-faults` (`BD-037`, `GATE-TAPE-01 (f)`): the positive control (its committed gate set
/// read back through `fdcare-ingest read`: the flagged `1.22` lane exits `4` `Stale` on a plain
/// read and refuses `234` only on a gate-eligible one), each of the twelve planted faults, the
/// guard-order combinations, and the full `xtask tape-faults --json` summary.
#[must_use]
pub fn tape_faults_e2e_script() -> Script {
    use crate::tape_faults::{COMBOS, TAPE_FAULTS, find_fault, first_guard_code};

    let mut steps = Vec::with_capacity(4 + TAPE_FAULTS.len() + COMBOS.len());
    let x = |args: &[&str]| -> Vec<String> {
        std::iter::once("xtask")
            .chain(args.iter().copied())
            .map(str::to_owned)
            .collect()
    };

    steps.push(Step::new(
        "tape-faults-positive-control",
        x(&[
            "tape-faults",
            "--control",
            "--scratch",
            "tape-faults/control",
        ]),
        expect_with_paths(
            Expect::ok(),
            &[
                ("/ok", JsonValue::Bool(true)),
                ("/mode", JsonValue::str("control")),
                ("/as_expected", JsonValue::Bool(true)),
                ("/ingest/committed_rows", JsonValue::Int(4)),
                ("/ingest/monitor_reads/0/source_id", JsonValue::str("1.22")),
                ("/ingest/monitor_reads/0/exit_code", JsonValue::Int(4)),
                ("/ingest/monitor_reads/0/refused", JsonValue::Bool(false)),
                ("/ledger/scoring_ran", JsonValue::Bool(true)),
                ("/ledger/resolutions", JsonValue::Int(3)),
            ],
        ),
    ));
    let gate_manifest = "tape-faults/control/ingest/gate/tape_gate_manifest.jsonl";
    steps.push(Step::new(
        "tape-faults-control-stale-read-exit-4",
        vec![
            "fdcare-ingest".to_owned(),
            "read".to_owned(),
            "--manifest".to_owned(),
            gate_manifest.to_owned(),
            "--source".to_owned(),
            "1.22".to_owned(),
        ],
        expect_with_paths(
            Expect::ok().with_exit(4),
            &[
                ("/ok", JsonValue::Bool(true)),
                ("/source_id", JsonValue::str("1.22")),
                ("/freshness_state", JsonValue::str("Stale")),
            ],
        ),
    ));
    steps.push(Step::new(
        "tape-faults-control-stale-gate-read-refuse-234",
        vec![
            "fdcare-ingest".to_owned(),
            "read".to_owned(),
            "--manifest".to_owned(),
            gate_manifest.to_owned(),
            "--source".to_owned(),
            "1.22".to_owned(),
            "--gate-eligible".to_owned(),
        ],
        expect_with_paths(
            Expect::ok()
                .with_exit(6)
                .with_refusal(RefusalCode::from_u16(234)),
            &[("/ok", JsonValue::Bool(false))],
        ),
    ));

    for f in &TAPE_FAULTS {
        steps.push(Step::new(
            format!("tape-faults-fault-{}-{}", f.kind(), f.variant()),
            x(&["tape-faults", "--fault", f.id]),
            tape_faults_refusal_expect(
                f.expected_code,
                &[
                    ("/fault", JsonValue::str(f.id)),
                    ("/kind", JsonValue::str(f.kind())),
                    ("/variant", JsonValue::str(f.variant())),
                ],
            ),
        ));
    }

    for (i, ids) in COMBOS.iter().enumerate() {
        let set: Vec<_> = ids
            .iter()
            .map(|id| find_fault(id).expect("combo ids are enumerated faults"))
            .collect();
        let code = first_guard_code(&set).expect("non-empty combo");
        steps.push(Step::new(
            format!("tape-faults-combo-{i}-first-guard-{code}"),
            x(&["tape-faults", "--combo", &ids.join(",")]),
            tape_faults_refusal_expect(code, &[]),
        ));
    }

    let total = i128::try_from(TAPE_FAULTS.len()).unwrap_or(i128::MAX);
    let combos = i128::try_from(COMBOS.len()).unwrap_or(i128::MAX);
    steps.push(Step::new(
        "tape-faults-summary-12-of-12",
        x(&["tape-faults", "--json"]),
        expect_with_paths(
            Expect::ok(),
            &[
                ("/ok", JsonValue::Bool(true)),
                ("/faults_total", JsonValue::Int(total)),
                ("/faults_refused_as_expected", JsonValue::Int(total)),
                ("/control_passed", JsonValue::Bool(true)),
                ("/stale_read_exit_code", JsonValue::Int(4)),
                ("/combos_first_guard", JsonValue::Int(combos)),
                ("/idempotent", JsonValue::Int(total)),
                ("/persisted_on_refusal", JsonValue::Int(0)),
            ],
        ),
    ));

    Script {
        name: "tape-faults".to_owned(),
        description: "BD-037 GATE-TAPE-01 (f): positive control (flagged stale read exits 4, gate read refuses 234), 12 planted snapshot faults refused 250/251/252/221/234/226 with nothing persisted, guard-order combinations, idempotent suite summary".to_owned(),
        world_id: "sim-tape-faults-001".to_owned(),
        seed: 37,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// BD-047: immutable source capture -> real CLI change diagnostics -> restoration and corruption.
#[must_use]
pub fn doctor_law_e2e_script() -> Script {
    fn step(name: &str, phase: &str, expect: Expect) -> Step {
        Step::new(
            name,
            vec!["xtask".into(), "doctor-law-fixture".into(), phase.into()],
            expect,
        )
    }
    fn fixture(phase: &str) -> Expect {
        Expect::ok()
            .with_json_path("/ok", JsonValue::Bool(true))
            .and_then(|e| e.with_json_path("/phase", JsonValue::str(phase)))
            .and_then(|e| e.with_json_path("/provenance", JsonValue::str("Fixture")))
            .expect("doctor-law fixture expectation")
    }
    let unverified_pack = Expect::ok()
        .with_exit(4)
        .with_json_path("/data/doctor/component", JsonValue::str("law_pack"))
        .and_then(|e| e.with_json_path("/data/doctor/status", JsonValue::str("degraded")))
        .and_then(|e| e.with_json_path("/data/doctor/verification/status", JsonValue::str("degraded")))
        .and_then(|e| e.with_json_path("/data/doctor/verification/state", JsonValue::str("unverified_editions")))
        .and_then(|e| e.with_json_path("/data/doctor/verification/facts/assumed_editions", JsonValue::str("1")))
        .and_then(|e| e.with_json_path("/data/doctor/verification/facts/verified_editions", JsonValue::str("0")))
        .and_then(|e| e.with_json_path("/data/doctor/verification/facts/coverage_complete", JsonValue::Bool(true)))
        .expect("doctor-law retains Assumed verification with complete persisted coverage");
    let healthy = unverified_pack.clone()
        .with_json_path("/data/doctor/source_status", JsonValue::str("healthy"))
        .and_then(|e| e.with_json_path("/data/doctor/source_checks", JsonValue::str("3")))
        .and_then(|e| e.with_json_path("/data/doctor/changed_count", JsonValue::str("0")))
        .and_then(|e| e.with_json_path("/data/doctor/missing_count", JsonValue::str("0")))
        .and_then(|e| {
            e.with_json_path(
                "/data/doctor/original_unavailable_count",
                JsonValue::str("0"),
            )
        })
        .and_then(|e| e.with_json_path("/data/doctor/changes", JsonValue::Array(Vec::new())))
        .expect("doctor-law healthy expectation");
    let changed = unverified_pack
        .with_json_path("/data/doctor/source_status", JsonValue::str("degraded"))
        .and_then(|e| e.with_json_path("/data/doctor/changed_count", JsonValue::str("1")))
        .and_then(|e| {
            e.with_json_path(
                "/data/doctor/changes/0/source",
                JsonValue::str(crate::doctor_law::CHANGED_SOURCE),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/data/doctor/changes/0/pinned_digest",
                JsonValue::str(
                    fdcare_core::ids::Digest32::blake3(&crate::doctor_law::original_bytes(1))
                        .to_hex(),
                ),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/data/doctor/changes/0/current_digest",
                JsonValue::str(
                    fdcare_core::ids::Digest32::blake3(crate::doctor_law::CHANGED_BYTES).to_hex(),
                ),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/data/doctor/changes/0/original_replayable",
                JsonValue::Bool(true),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/data/doctor/automatic_edition_review",
                JsonValue::Bool(false),
            )
        })
        .and_then(|e| {
            e.with_json_path(
                "/data/doctor/shadow_packets_invalidated",
                JsonValue::Bool(false),
            )
        })
        .and_then(|e| e.with_json_path("/data/doctor/source_text_returned", JsonValue::Bool(false)))
        .expect("doctor-law changed-source expectation");
    let preserved = fixture("audit")
        .with_evidence(PathPat::Exact(crate::doctor_law::FIXTURE_EDITION.into()))
        .with_evidence(PathPat::Exact(crate::doctor_law::FIXTURE_HISTORY.into()));
    Script {
        name: "doctor-law".into(),
        description: "BD-047: real law-pack diagnostics over three immutable synthetic source captures, changed digest, restoration, preserved originals and corrupt history refusal".into(),
        world_id: "sim-doctor-law-001".into(),
        seed: 47,
        steps: vec![
            step("doctor-law-seed-three-sources", "seed", fixture("seed").with_evidence(PathPat::Exact(crate::doctor_law::FIXTURE_HISTORY.into()))),
            step("doctor-law-unchanged-digests", "doctor", healthy.clone()),
            step("doctor-law-append-changed-capture", "change", fixture("change")),
            step("doctor-law-exactly-one-change", "doctor", changed),
            step("doctor-law-append-restored-capture", "restore", fixture("restore")),
            step("doctor-law-restored-digest-clears-listing", "doctor", healthy),
            step("doctor-law-originals-remain-replayable", "audit", preserved.clone()),
            step("doctor-law-corrupt-historical-capture", "corrupt", fixture("corrupt")),
            step("doctor-law-corrupt-digest-refuses-251", "doctor", Expect::ok().with_exit(8).with_refusal(RefusalCode::from_u16(251))),
            step("doctor-law-edition-and-originals-still-unchanged", "audit", preserved),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// Composed WP-37 M0 end-to-end script (`fdc-program-upi.1.94`, `e2e:wp-37-m0`).
///
/// BD-221 (`GATE-DOCSCHEMA-01`: every generated plan region equals its source, in its part and in
/// the plan of record) -> BD-227 (the M0 `FMT-EVIDBUNDLE-1` bundle rebuilt byte-identically, its
/// claim map checked, BD-221's region sources listed as schema files with BD-221's digests, laid
/// out in the sandbox and verified there by the `xtask` decoder) -> the compiled `fdcare verify`
/// of that bundle. Negatives on sandbox copies whose pristine state passes first: hand edits of
/// each generated region and of the plan of record, a source edit without regeneration, a changed
/// region-source byte (`235`), a withheld gate record (`232`), banned criterion wording (`490`), a
/// restamped claim map (stale), plus the `524`/`325` hard-rule probes.
#[must_use]
pub fn wp37_m0_e2e_script() -> Script {
    let x = |args: &[&str]| -> Vec<String> {
        ["xtask", "wp37-m0"]
            .iter()
            .chain(args.iter())
            .map(|s| (*s).to_owned())
            .collect()
    };
    let f = |args: &[&str]| -> Vec<String> {
        std::iter::once("fdcare")
            .chain(args.iter().copied())
            .map(str::to_owned)
            .collect()
    };
    let with = |base: Expect, paths: &[(&str, JsonValue)]| -> Expect {
        paths
            .iter()
            .try_fold(base, |e, (p, v)| e.with_json_path(p, v.clone()))
            .expect("wp37-m0 expectation is well-formed")
    };
    let positive = |bead: &str, out: &str, paths: &[(&str, JsonValue)]| -> Expect {
        let base = with(
            Expect::ok(),
            &[
                ("/ok", JsonValue::Bool(true)),
                ("/bead", JsonValue::str(bead)),
            ],
        );
        with(base, paths).with_evidence(PathPat::Exact(out.to_owned()))
    };
    let docschema_neg = |name: &str, step: &str, case: &str, codes: &[(&str, &str)]| -> Step {
        let mut paths = vec![
            ("/ok".to_owned(), JsonValue::Bool(false)),
            ("/bead".to_owned(), JsonValue::str("BD-221")),
            ("/case".to_owned(), JsonValue::str(case)),
            ("/control_passed".to_owned(), JsonValue::Bool(true)),
            (
                "/violations".to_owned(),
                JsonValue::Int(i128::try_from(codes.len()).unwrap_or(0)),
            ),
            (
                "/parts_repaired_by_regeneration".to_owned(),
                JsonValue::Bool(true),
            ),
        ];
        for (i, (code, path)) in codes.iter().enumerate() {
            paths.push((format!("/codes/{i}"), JsonValue::str(*code)));
            paths.push((format!("/paths/{i}"), JsonValue::str(*path)));
        }
        let paths: Vec<(&str, JsonValue)> =
            paths.iter().map(|(p, v)| (p.as_str(), v.clone())).collect();
        Step::new(name, x(&[step]), with(Expect::ok().with_exit(1), &paths))
    };
    let bundle_neg = |name: &str, step: &str, exit: i32, code: u16, extra: &[(&str, JsonValue)]| {
        let base = with(
            Expect::ok()
                .with_exit(exit)
                .with_refusal(RefusalCode::from_u16(code)),
            &[
                ("/ok", JsonValue::Bool(false)),
                ("/bead", JsonValue::str("BD-227")),
                ("/control_passed", JsonValue::Bool(true)),
                ("/exit_code", JsonValue::Int(i128::from(exit))),
            ],
        );
        Step::new(name, x(&[step]), with(base, extra))
    };

    let bd221 = "wp37/bd221-docschema.json";
    let bd227 = "wp37/bd227-evidence-bundle.json";
    let verify = "wp37/bd227-fdcare-verify.json";
    let plan = "COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md";
    let p2 = "planning/plan_parts/P2.md";
    let kernelctl = "crates/fdcare-core/src/kernelctl.rs";

    Script {
        name: "wp-37-m0".to_owned(),
        description: "WP-37 M0 composed e2e: BD-221 GATE-DOCSCHEMA-01 (generated plan regions equal their sources) -> BD-227 M0 evidence bundle rebuilt, claim map checked, laid out and verified offline in the sandbox -> compiled fdcare verify + docschema hand-edit/source-edit negatives, 235/232/490 bundle negatives, restamped claim map, 524/325 probes".to_owned(),
        world_id: "sim-wp37-m0-001".to_owned(),
        seed: 37,
        steps: vec![
            Step::new(
                "bd221-docschema",
                x(&["bd221-docschema", "--out", bd221]),
                positive(
                    "BD-221",
                    bd221,
                    &[
                        ("/gate", JsonValue::str("GATE-DOCSCHEMA-01")),
                        ("/violations", JsonValue::Int(0)),
                        ("/regions", JsonValue::Int(3)),
                        ("/region_ids/0", JsonValue::str("kernelctl-struct")),
                        ("/region_ids/1", JsonValue::str("kernelctl-example")),
                        ("/region_ids/2", JsonValue::str("kernels-table")),
                        ("/part_current", JsonValue::Int(3)),
                        ("/plan_current", JsonValue::Int(3)),
                        ("/render_idempotent", JsonValue::Int(3)),
                    ],
                ),
            ),
            Step::new(
                "bd227-evidence-bundle",
                x(&["bd227-evidence-bundle", "--docschema", bd221, "--out", bd227]),
                positive(
                    "BD-227",
                    bd227,
                    &[
                        ("/audit", JsonValue::str("AUDIT-EVIDENCE-BUNDLE-M0")),
                        ("/format", JsonValue::str("FMT-EVIDBUNDLE-1")),
                        ("/render_identical", JsonValue::Bool(true)),
                        ("/reader_accepts", JsonValue::Bool(true)),
                        ("/criteria", JsonValue::Int(6)),
                        ("/region_sources_listed", JsonValue::Int(2)),
                        ("/sandbox_violations", JsonValue::Int(0)),
                        ("/bundle", JsonValue::str("wp37/bundle/evidence/M0.toml")),
                        ("/filed_reader_accepts", JsonValue::Bool(true)),
                    ],
                ),
            ),
            Step::new(
                "bd227-fdcare-verify",
                x(&["bd227-fdcare-verify", "--bundle", bd227, "--out", verify]),
                positive(
                    "BD-227",
                    verify,
                    &[
                        ("/verb", JsonValue::str("verify")),
                        ("/verified", JsonValue::Bool(true)),
                        ("/criteria", JsonValue::Int(6)),
                        ("/network", JsonValue::str("none")),
                    ],
                ),
            ),
            docschema_neg(
                "neg-docschema-struct-hand-edit",
                "neg-docschema-struct",
                "struct-hand-edit",
                &[("drift", p2)],
            ),
            docschema_neg(
                "neg-docschema-example-hand-edit",
                "neg-docschema-example",
                "example-hand-edit",
                &[("drift", p2)],
            ),
            docschema_neg(
                "neg-docschema-table-hand-edit",
                "neg-docschema-table",
                "table-hand-edit",
                &[("drift", p2)],
            ),
            docschema_neg(
                "neg-docschema-plan-of-record-hand-edit",
                "neg-docschema-plan",
                "plan-of-record-hand-edit",
                &[("plan_stale", plan)],
            ),
            docschema_neg(
                "neg-docschema-source-not-regenerated",
                "neg-docschema-source",
                "source-edit-not-regenerated",
                &[("drift", p2), ("plan_stale", plan)],
            ),
            bundle_neg(
                "neg-235-region-source-byte",
                "neg-235-region-source",
                8,
                235,
                &[
                    ("/path", JsonValue::str(kernelctl)),
                    ("/fix_verb", JsonValue::str("why")),
                ],
            ),
            bundle_neg(
                "neg-232-gate-record-withheld",
                "neg-232-record-withheld",
                6,
                232,
                &[("/path", JsonValue::str("gate_records/GATE-DOCSCHEMA-01.toml"))],
            ),
            bundle_neg(
                "neg-490-banned-criterion-wording",
                "neg-490-claim-wording",
                7,
                490,
                &[
                    ("/edited", JsonValue::str("EXIT-M0-1")),
                    ("/restamped_reader_accepts", JsonValue::Bool(true)),
                ],
            ),
            Step::new(
                "neg-claim-map-restamped-stale",
                x(&["neg-claim-map-restamped"]),
                with(
                    Expect::ok().with_exit(1),
                    &[
                        ("/ok", JsonValue::Bool(false)),
                        ("/bead", JsonValue::str("BD-227")),
                        ("/control_passed", JsonValue::Bool(true)),
                        ("/restamped_reader_accepts", JsonValue::Bool(true)),
                        ("/codes/0", JsonValue::str("bundle.stale")),
                    ],
                ),
            ),
            Step::new(
                "hard-rule-no-agent-reserved-act-524",
                f(&["act", "attest", "DispositionReleased", "--json"]),
                with(
                    Expect::ok()
                        .with_exit(8)
                        .with_refusal(RefusalCode::from_u16(524)),
                    &[
                        ("/status", JsonValue::str("refused")),
                        ("/refusal/code", JsonValue::str("FDCARE-REF-524")),
                    ],
                ),
            ),
            Step::new(
                "hard-rule-real-lane-closed-325",
                f(&["--world", "real-prod-001", "scope", "status", "--json"]),
                with(
                    Expect::ok()
                        .with_exit(7)
                        .with_refusal(RefusalCode::from_u16(325)),
                    &[
                        ("/status", JsonValue::str("refused")),
                        ("/refusal/code", JsonValue::str("FDCARE-REF-325")),
                        ("/refusal/fix_cmd/verb", JsonValue::str("world list")),
                    ],
                ),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

// The week-one lab Tape has entries but deliberately lacks source documents.
// Only the absent selector may reach that independent 235. The binary's
// demand_tape_inspect_cli tests also compare two fully populated sources.
fn demand_source_selection_script() -> Script {
    let step = |phase: &str, expect: Expect| Step::new(
        phase, vec!["xtask".into(), "m0-reads-fixture".into(), phase.into()], expect,
    );
    let head = || Expect::ok().with_json_path("/verb", JsonValue::str("ledger head"))
        .expect("ledger head pointer");
    let mut steps = vec![
        step("seed", Expect::ok().with_json_path("/world", JsonValue::str(crate::m0_reads::WORLD))
            .expect("seed world pointer")),
        step("head-baseline", head()),
    ];
    for (case, code, exit) in [
        ("unset", 235, 8), ("empty", 346, 2), ("blank", 346, 2), ("relative", 346, 2),
    ] {
        for (command, verb) in [
            ("lanes", "demand lanes"), ("vintages", "demand vintage list"), ("show", "demand show"),
        ] {
            let expect = Expect::ok().with_exit(exit)
                .with_refusal(RefusalCode::from_u16(code))
                .with_json_path("/verb", JsonValue::str(verb)).expect("verb pointer")
                .with_evidence(PathPat::Exact(crate::m0_reads::TRACE_LOG.to_owned()))
                .with_evidence(PathPat::Glob("m0-reads/demand-*-*.txt".into()));
            steps.push(step(&format!("demand-{case}-{command}"), expect));
        }
    }
    steps.push(step("head-after", head()));
    steps.push(step("demand-navigation", expect_with_paths(Expect::ok(), &[
        ("/verb", JsonValue::str("demand vintage list")),
        ("/data/demand/source_mode", JsonValue::str("authenticated_tape")),
        ("/data/demand/authenticated_captures", JsonValue::str("3")),
        ("/data/demand/returned_rows", JsonValue::str("2")),
        ("/next_actions/0/command/verb", JsonValue::str("demand revisions")),
    ]).with_evidence(PathPat::Exact(format!("documented/{}", crate::m0_reads::TRACE_LOG)))));
    steps.push(step("archive-resume", expect_with_paths(Expect::ok(), &[
        ("/verb", JsonValue::str("demand vintage list")),
        ("/data/demand/source_mode", JsonValue::str("pinned_archive")),
        ("/data/demand/returned_rows", JsonValue::str("1")),
        ("/data/demand/rows/0/capture/vintage", JsonValue::str("res-2")),
    ]).with_evidence(PathPat::Exact(format!("documented/{}", crate::m0_reads::TRACE_LOG)))));
    steps.push(step("source-missing", expect_with_paths(Expect::ok().with_exit(4), &[
        ("/verb", JsonValue::str("data status")),
        ("/data/sources/lanes/0/lane", JsonValue::str("statcan-13-10-0768")),
        ("/data/sources/lanes/0/availability", JsonValue::str("MissingAtAnchor")),
        ("/data/sources/lanes/0/retained_captures", JsonValue::str("0")),
    ])));
    steps.push(step("source-rights", expect_with_paths(Expect::ok(), &[
        ("/latest/wonder-provisional-residence", JsonValue::str("res-2")),
        ("/latest/wonder-provisional-occurrence", JsonValue::str("occ-1")),
    ])));
    steps.push(step("archive-skip", Expect::ok().with_exit(2)
        .with_refusal(RefusalCode::from_u16(346))
        .with_json_path("/verb", JsonValue::str("demand vintage list")).expect("archive verb")
        .with_evidence(PathPat::Exact(format!("documented/{}", crate::m0_reads::TRACE_LOG)))));
    Script {
        name: "demand-source-selection".into(),
        description: "Check archive selection, then follow both authenticated WONDER bases from status to vintages and verify unchanged partition bytes.".into(),
        world_id: "sim-demand-source-001".into(),
        seed: 97,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

// Reuse WP-37's real builder, isolated tree, CLI verifier and restamped
// forgery probes. The inspection step never replaces the checkout bundle.
fn due_default_steps() -> Vec<Step> {
    use crate::evidence::due;
    let run = |case: Option<&str>| {
        let mut args = vec!["xtask".to_owned(), "evidence-m0".to_owned(), "--due".to_owned()];
        args.extend(case.map(str::to_owned));
        args
    };
    let with = |expect: Expect, fields: Vec<(String, JsonValue)>| {
        fields.into_iter().fold(expect, |expect, (at, value)| {
            expect.with_json_path(&at, value).expect("due-default pointer")
        })
    };
    let field = |at: &str, value: JsonValue| (at.to_owned(), value);
    let open = JsonValue::str("OPEN-TRUST-1");
    let mut steps = vec![
        Step::new("due-defaults", run(None), with(Expect::ok(), vec![
            field("/due", JsonValue::Int(23)),
            field("/ok", JsonValue::Bool(true)),
            field("/met", JsonValue::Bool(false)),
            field("/findings", JsonValue::Array(Vec::new())),
            field("/unmet/0/id", open.clone()),
        ])),
        Step::new("due-code-drift", run(Some("code-drift")), with(Expect::ok(), vec![
            field("/altered", JsonValue::Int(23)),
            field("/missed", JsonValue::Array(Vec::new())),
        ])),
    ];
    for (case, refusal, findings) in due::CASES {
        let mut fields = vec![field("/case", JsonValue::str(case)), field("/ok", JsonValue::Bool(findings.is_empty()))];
        for (i, (id, kind)) in findings.iter().enumerate() {
            fields.push((format!("/findings/{i}/id"), JsonValue::str(*id)));
            fields.push((format!("/findings/{i}/kind"), JsonValue::str(*kind)));
        }
        match case {
            "counsel-denies" => fields.extend([
                field("/met", JsonValue::Bool(false)),
                field("/unmet/0/id", JsonValue::str("OPEN-DATA-9")),
                field("/unmet/1/id", open.clone()),
            ]),
            "covered-control" => fields.push(field("/met", JsonValue::Bool(true))),
            _ => {}
        }
        let expect = refusal.map_or_else(Expect::ok, |code| {
            // STALE exits 6; VERIFY and SCOPE-VERIFY exit 8.
            Expect::ok().with_exit(if code == 232 { 6 } else { 8 }).with_refusal(RefusalCode::from_u16(code))
        });
        steps.push(Step::new(format!("due-{case}"), run(Some(case)), with(expect, fields)));
    }
    steps
}

fn m0_evidence_claims_script() -> Script {
    let mut steps = vec![Step::new(
        "inspect-current-claims",
        vec!["xtask".into(), "evidence-m0".into(), "--inspect".into()],
        Expect::ok()
            .with_json_path("/verified_rebuild", JsonValue::Bool(true))
            .and_then(|e| e.with_json_path("/criteria", JsonValue::Int(6)))
            .expect("evidence inspection")
            .with_evidence(PathPat::Exact("gate_records/GATE-TAPE-01.toml".into()))
            .with_evidence(PathPat::Exact("gate_records/GATE-TAPE-01-f.toml".into())),
    )];
    steps.extend(wp37_m0_e2e_script().steps.into_iter().filter(|step| {
        matches!(step.name.as_str(), "bd221-docschema" | "bd227-evidence-bundle"
            | "bd227-fdcare-verify" | "neg-235-region-source-byte" | "neg-232-gate-record-withheld"
            | "neg-490-banned-criterion-wording" | "neg-claim-map-restamped-stale")
    }));
    steps.extend(due_default_steps());
    Script {
        name: "m0-evidence-claims".into(),
        description: "Rebuild the claim map twice, verify with both readers and reject altered evidence".into(),
        world_id: "sim-evidence-claims-001".into(),
        seed: 106,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

fn gate_bound_precision_script() -> Script {
    use crate::evidence::bounds;
    let mut math = Expect::ok()
        .with_json_path("/conditional_iid", JsonValue::Bool(true))
        .and_then(|e| e.with_json_path("/unearned", JsonValue::Int(6)))
        .expect("conditional bound count")
        .with_evidence(PathPat::Exact("planning/plan_parts/tools/p6_gate_arith.py".into()));
    // Independently calculated with integer powers in the Python plan tool.
    for (i,(n,lo,below)) in [
        (20,139108340,false),(24,117346156,false),(25,112928145,true),
        (30,95033852,false),(59,49507609,false),(60,48702913,true),
        (200,14867039,true),(299,9969146,true),(300,9936081,false),(301,9903235,false),
    ].into_iter().enumerate() {
        for (key,value) in [("n",JsonValue::Int(n)),("lo_ppb",JsonValue::Int(lo)),
            ("hi_ppb",JsonValue::Int(lo+1)),("below",JsonValue::Bool(below))] {
            math=math.with_json_path(&format!("/examples/{i}/{key}"),value).expect("example pointer");
        }
    }
    let mut steps = vec![Step::new("ten-conditional-bounds",
        vec!["xtask".into(),"evidence-m0".into(),"--bounds".into()], math)];
    for &(case,n,decision) in bounds::PROBES {
        let mut expect=Expect::ok();
        let events=i128::from(case=="one-event");
        for (key,value) in [
            ("synthetic",JsonValue::Bool(true)),("source",JsonValue::str(bounds::source_pin())),
            ("generator",JsonValue::str(bounds::generator_pin())),("unit",JsonValue::str("firewall-cell")),
            ("selection",JsonValue::str(match case {
                "exact-battery"=>"enumerated","adaptive"=>"adaptive-review",_=>"iid-with-replacement"
            })),
            ("events",JsonValue::Int(events)),("draws",JsonValue::Int(n as i128)),
            ("confidence",JsonValue::str("95%")),("comparison",JsonValue::str("<")),
            ("printed",JsonValue::str("4.95%")),("decision",JsonValue::str(decision)),
            ("blocked",JsonValue::Bool(matches!(decision,"inequality-failed"|"inapplicable"))),
            ("exact_battery",JsonValue::str(if events==0 {"passed"} else {"failed"})),
        ] {
            expect=expect.with_json_path(&format!("/{key}"),value).expect("bound evidence pointer");
        }
        if matches!(decision,"inequality-failed"|"conditional-pass"){
            let lo=if n==59 {49_507_609} else {48_702_913};
            expect=expect.with_json_path("/lo_ppb",JsonValue::Int(lo))
                .and_then(|e|e.with_json_path("/hi_ppb",JsonValue::Int(lo+1))).expect("certified bracket");
        }
        let root=format!("wp37/neg/gate-bound-{case}");
        for path in ["gate_records/GATE-DATA-01-bound-control.toml",
            "gate_records/AUDIT-BOUND-CONTROL.toml","evidence/M0.toml"] {
            expect=expect.with_evidence(PathPat::Exact(format!("{root}/{path}")));
        }
        steps.push(Step::new(case, vec!["xtask".into(),"wp37-m0".into(),
            "gate-bound-precision".into(),case.into()],expect));
    }
    Script {
        name:"gate-bound-precision".into(),
        description:"Separate exact battery outcomes from registered one-sided 95% zero-event claims".into(),
        world_id:"sim-gate-bounds-001".into(), seed:111, steps,
        expected_failed_steps:0,golden_log_relpath:None,
    }
}

/// Return every registered e2e script in deterministic alphabetical order by name.
#[must_use]
pub fn registered_scripts() -> Vec<Script> {
    let mut scripts = vec![
        anchor_e2e_script(),
        asks_e2e_script(),
        crate::atlas::gaps_script(),
        crate::atlas::skeleton_script(),
        crate::demand::e2e_script(),
        crate::cdc_editions::e2e_script(),
        crate::crossings::bench::e2e_script(),
        crate::scope::transition::e2e_script(),
        crate::sci::e2e_script(),
        crate::sci::gate::e2e_script(),
        crate::sci::blind::e2e_script(),
        crate::sci::kpi::e2e_script(),
        crate::sci::public::e2e_script(),
        crate::cli_reads::ask_script(),
        crate::cli_reads::firewall_script(),
        crate::linked_reads::e2e_script(),
        crate::reads_access::e2e_script(),
        crate::reads_access::data_verbs_script(),
        crate::reads_atlas::e2e_script(),
        crate::wp07::e2e_script(),
        crate::wp09::e2e_script(),
        crate::trust_base::script(),
        crate::verb_behavior::e2e_script(),
        check_envelopes_e2e_script(),
        check_features_e2e_script(),
        cli_parity_e2e_script(),
        demand_source_selection_script(),
        doctor_law_e2e_script(),
        firewall_arm_a_e2e_script(),
        firewall_arms_bcd_e2e_script(),
        crate::forecast_register::e2e_script(),
        format_exit_transition_script(),
        formats_freeze_e2e_script(),
        harness_selftest_script(),
        ingest_airlock_e2e_script(),
        ingest_readmission_script(),
        lab_run_e2e_script(),
        lift_check_e2e_script(),
        m0_reads_core_e2e_script(),
        crate::m0_reads_custody::e2e_script(),
        crate::m0_reads_law::e2e_script(),
        orientation_m0_e2e_script(),
        crate::owner_m0::distribution_script(),
        owner_verification_script(),
        registries_e2e_script(),
        scalar_goldens_e2e_script(),
        scope_checks_e2e_script(),
        m0_command_scope_script(),
        scope_status_e2e_script(),
        crate::skeleton_m0::e2e_script(),
        snapshot_day1_e2e_script(),
        stack_drift_e2e_script(),
        crate::statcan_stale::e2e_script(),
        tape_faults_e2e_script(),
        tape_register_e2e_script(),
        thc_internal_terms_script(),
        crate::web_scope::script(),
        crate::web_vintage::script(),
        why_e2e_script(),
        crate::wonder_lane::e2e_script(),
        crate::sealer_lanes::e2e_script(),
        crate::world_binding::e2e_script(),
        workspace_checks_e2e_script(),
        wp02_m0_e2e_script(),
        wp03_m0_e2e_script(),
        wp04_m0_e2e_script(),
        wp05_m0_e2e_script(),
        wp06_m0_e2e_script(),
        crate::wp11::e2e_script(),
        wp13_m0_e2e_script(),
        register_operation_retry(),
        crate::wp13::restart::script(),
        wp14_m0_e2e_script(),
        wp37_m0_e2e_script(),
        m0_evidence_claims_script(),
        gate_bound_precision_script(),
        crate::wp38::e2e_script(),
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
