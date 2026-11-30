//! Integration, golden drift, fuzz, and `e2e:noclaim` tests for `BD-029`
//! (`fdc-program-upi.1.31`: Lexicon; 12 golden flags without setters).
//!
//! Exercises:
//! 1. `golden:flags-false` checked-in golden (`crates/fdcare-claim/tests/goldens/flags_false.json`)
//!    generated directly from `registries/no_claim_words.toml`, plus planted drift refusals (`237`).
//! 2. Protected-registry enforcement: `.github/CODEOWNERS` protects `/registries/no_claim_words.toml`
//!    and no verb in `registries/verbs.toml` writes `no_claim_words.toml`.
//! 3. `e2e:noclaim`: runs all 14 banned phrases + >= 45 planted agent-drafted staff-text variants
//!    (`490 NoClaimWording`, exit 7, fix `fdcare robot-docs lexicon`), all 14 permitted forms and
//!    5 exempt classes, all 12 true-flag & malformed-flag envelope checks (`237 EnvelopeFlagViolation`,
//!    exit 8, fix `output quarantined (G-ENV-1)`), and deterministic `fuzz:noclaim` (2,048 inputs),
//!    writing a non-PII `FMT-E2E-LOG-1` (`schema_version = 1`) JSONL log to
//!    `target/test-logs/noclaim.jsonl` (printing the log path on any failure).

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use fdcare_claim::noclaim::{
    ALLOWLISTED_TECHNICAL_PHRASES, CANONICAL_DISCLAIMER, ExemptClass, FlagViolationReason,
    NO_CLAIM_FLAG_KEYS, NO_CLAIM_WORDS_RELPATH, NoClaimError, NoClaimFlags, NoClaimLexicon,
    TextSegment, generate_flags_false_golden, render_flags_false_golden_json,
    verify_envelope_flags_json, verify_flags_false_golden, verify_flags_json,
};
use fdcare_core::ids::Digest32;
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_core::registry::Milestone;

const GOLDEN_RELPATH: &str = "crates/fdcare-claim/tests/goldens/flags_false.json";
const LOG_RELPATH: &str = "target/test-logs/noclaim.jsonl";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn load_live_lexicon() -> NoClaimLexicon {
    let path = repo_root().join(NO_CLAIM_WORDS_RELPATH);
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read '{}': {e}", path.display()));
    NoClaimLexicon::from_registry_toml(&raw, Milestone::M0)
        .expect("live registries/no_claim_words.toml must parse and pass digest check")
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

struct JsonlStep {
    step_index: usize,
    step: String,
    command: Vec<String>,
    envelope_digest: String,
    exit_code: i32,
    refusal_code: Option<&'static str>,
    refusal_fix: Option<&'static str>,
    duration_ms: u64,
    evidence_paths: Vec<String>,
    expect: String,
    observed: String,
    ok: bool,
}

impl JsonlStep {
    fn to_json_line(&self, zero_timing: bool) -> String {
        let ts = if zero_timing {
            "1970-01-01T00:00:00Z"
        } else {
            "2026-11-30T00:00:00Z"
        };
        let dur = if zero_timing { 0 } else { self.duration_ms };
        let cmd_json = self
            .command
            .iter()
            .map(|c| format!("\"{}\"", json_escape(c)))
            .collect::<Vec<_>>()
            .join(",");
        let ev_json = self
            .evidence_paths
            .iter()
            .map(|p| format!("\"{}\"", json_escape(p)))
            .collect::<Vec<_>>()
            .join(",");
        let mut line = String::with_capacity(384);
        line.push_str("{\"schema_version\":1,\"record\":\"step\",\"ts\":\"");
        line.push_str(ts);
        line.push_str("\",\"step_index\":");
        line.push_str(&self.step_index.to_string());
        line.push_str(",\"test\":\"e2e:noclaim\",\"step\":\"");
        line.push_str(&json_escape(&self.step));
        line.push_str("\",\"command\":[");
        line.push_str(&cmd_json);
        line.push_str("],\"world_id\":\"sim-noclaim-001\",\"seed\":29,\"envelope_digest\":\"");
        line.push_str(&self.envelope_digest);
        line.push_str("\",\"exit_code\":");
        line.push_str(&self.exit_code.to_string());
        if let Some(code) = self.refusal_code {
            line.push_str(",\"refusal_code\":\"");
            line.push_str(code);
            line.push('"');
        }
        if let Some(fix) = self.refusal_fix {
            line.push_str(",\"refusal_fix\":\"");
            line.push_str(&json_escape(fix));
            line.push('"');
        }
        line.push_str(",\"duration_ms\":");
        line.push_str(&dur.to_string());
        line.push_str(",\"evidence_paths\":[");
        line.push_str(&ev_json);
        line.push_str("],\"assertions\":[{\"expect\":\"");
        line.push_str(&json_escape(&self.expect));
        line.push_str("\",\"observed\":\"");
        line.push_str(&json_escape(&self.observed));
        line.push_str("\",\"ok\":");
        line.push_str(if self.ok { "true" } else { "false" });
        line.push_str("}],\"result\":\"");
        line.push_str(if self.ok { "pass" } else { "fail" });
        line.push_str("\"}");
        line
    }
}

#[test]
fn golden_flags_false_matches_checked_in_file_and_detects_drift() {
    let lex = load_live_lexicon();
    let golden_path = repo_root().join(GOLDEN_RELPATH);
    let checked_in = fs::read_to_string(&golden_path)
        .unwrap_or_else(|e| panic!("missing checked-in '{}': {e}", golden_path.display()));

    let generated = generate_flags_false_golden(&lex);
    assert_eq!(
        checked_in,
        generated.canonical_json,
        "checked-in {} drifted from real lexicon output of render_flags_false_golden_json",
        golden_path.display()
    );

    let verified = verify_flags_false_golden(&lex, &checked_in)
        .expect("checked-in golden:flags-false must pass verification");
    assert_eq!(verified, generated.golden_digest);
    assert_eq!(render_flags_false_golden_json(&lex), checked_in);

    // Drift test 1: flipping any flag in the checked-in golden fails with 237.
    let flipped = checked_in.replacen(
        "\"execution_authorized\":false",
        "\"execution_authorized\":true",
        1,
    );
    let err_flip = verify_flags_false_golden(&lex, &flipped)
        .expect_err("flipped flag in golden:flags-false must fail 237");
    assert_eq!(err_flip.code(), 237);
    assert_eq!(err_flip.exit_code(), 8);

    // Drift test 2: modifying a lexicon entry causes drift against the checked-in golden.
    let mut rows: Vec<_> = lex.rows_in_id_order().into_iter().cloned().collect();
    rows[13].phrase = "IFRS-compliant".to_owned();
    let drifted_lex =
        NoClaimLexicon::from_rows(rows, lex.registry_digest()).expect("drifted lexicon compiles");
    let err_lex = verify_flags_false_golden(&drifted_lex, &checked_in)
        .expect_err("lexicon change must trigger golden:flags-false drift refusal");
    assert!(matches!(
        err_lex,
        NoClaimError::EnvelopeFlagViolation {
            reason: FlagViolationReason::GoldenDrift,
            ..
        }
    ));
}

#[test]
fn no_claim_words_registry_is_codeowners_protected_and_has_no_writer_verb() {
    let root = repo_root();
    let codeowners = fs::read_to_string(root.join(".github/CODEOWNERS"))
        .expect("read .github/CODEOWNERS");
    let has_owner_line = codeowners.lines().any(|line| {
        let trimmed = line.trim();
        !trimmed.is_empty()
            && !trimmed.starts_with('#')
            && trimmed.starts_with("/registries/no_claim_words.toml")
            && trimmed.contains('@')
    });
    assert!(
        has_owner_line,
        ".github/CODEOWNERS must protect /registries/no_claim_words.toml with a human owner"
    );

    let verbs_toml =
        fs::read_to_string(root.join("registries/verbs.toml")).expect("read registries/verbs.toml");
    assert!(
        !verbs_toml.contains("no_claim_words") && !verbs_toml.contains("lexicon-set"),
        "no CLI verb may write or mutate registries/no_claim_words.toml"
    );
}

#[test]
fn e2e_noclaim_writes_jsonl_log_with_490_237_and_fuzz_verdicts() {
    let root = repo_root();
    let lex = load_live_lexicon();
    let log_path = root.join(LOG_RELPATH);

    let mut steps: Vec<JsonlStep> = Vec::new();

    // Step 0: Verify checked-in golden:flags-false against real lexicon.
    let t0 = Instant::now();
    let golden_raw =
        fs::read_to_string(root.join(GOLDEN_RELPATH)).expect("read golden:flags-false");
    let golden_digest = verify_flags_false_golden(&lex, &golden_raw).expect("verify golden");
    steps.push(JsonlStep {
        step_index: 0,
        step: "golden-flags-false-verify".to_owned(),
        command: vec![
            "fdcare-claim::noclaim".to_owned(),
            "verify_flags_false_golden".to_owned(),
            GOLDEN_RELPATH.to_owned(),
        ],
        envelope_digest: golden_digest.to_hex(),
        exit_code: 0,
        refusal_code: None,
        refusal_fix: None,
        duration_ms: t0.elapsed().as_millis() as u64,
        evidence_paths: vec![GOLDEN_RELPATH.to_owned(), NO_CLAIM_WORDS_RELPATH.to_owned()],
        expect: "golden:flags-false matches real lexicon and 12 false flags".to_owned(),
        observed: format!(
            "golden_digest={} lexicon_words={}",
            golden_digest.to_hex(),
            lex.len()
        ),
        ok: true,
    });

    // Step 1: Verify permitted forms + all 5 exempt classes pass with zero false positives.
    let t1 = Instant::now();
    let permitted_sample = format!(
        "{CANONICAL_DISCLAIMER} Computed under edition ED-US-TX-2026-V1 (verified 2026-03-15); \
         designated saleable by superintendent on 2026-03-15; listed as lawful in edition ED-US-TX-2026-V1; \
         IdentityVerified human act ACT-2026-0001 recorded by director on 2026-03-15; \
         flag keys: {}; artifact check: {}; incompliant draft rejected.",
        NO_CLAIM_FLAG_KEYS.join(", "),
        ALLOWLISTED_TECHNICAL_PHRASES.join(", ")
    );
    let receipt = lex
        .check_segments(&[
            TextSegment::SystemAuthored(&permitted_sample),
            TextSegment::QuotedUntrusted(
                "Family email: is our contract compliant, audited, and authorized for cremation?",
            ),
        ])
        .expect("permitted and exempt text must pass G-NOCLAIM-DC");
    let has_all_exempt = [
        ExemptClass::CanonicalDisclaimer,
        ExemptClass::FlagKey,
        ExemptClass::TypedIdentifier,
        ExemptClass::QuotedUntrustedPayload,
        ExemptClass::AllowlistedTechnicalPhrase,
    ]
    .iter()
    .all(|cls| receipt.exempt_hits.iter().any(|h| h.class == *cls));
    assert!(has_all_exempt, "expected all 5 exempt classes observed");
    steps.push(JsonlStep {
        step_index: 1,
        step: "permitted-and-exempt-pass".to_owned(),
        command: vec![
            "fdcare-claim::noclaim".to_owned(),
            "check_segments".to_owned(),
            "--exempt-classes=5".to_owned(),
        ],
        envelope_digest: receipt.text_digest.to_hex(),
        exit_code: 0,
        refusal_code: None,
        refusal_fix: None,
        duration_ms: t1.elapsed().as_millis() as u64,
        evidence_paths: vec![NO_CLAIM_WORDS_RELPATH.to_owned()],
        expect: "permitted forms and all 5 exempt classes pass with exit 0".to_owned(),
        observed: format!(
            "words_checked={} exempt_hits={}",
            receipt.words_checked,
            receipt.exempt_hits.len()
        ),
        ok: true,
    });

    // Step 2: Planted banned-phrase corpus (>= 40 variants in agent-drafted staff text -> 100% 490).
    let t2 = Instant::now();
    let planted_staff_corpus: &[(&str, &str)] = &[
        ("nc-01", "Draft reply: our GPL disclosure is compliant."),
        ("nc-01", "Preneed review summary: COMPLIANT with state rules."),
        ("nc-01", "Inspection note: сompliant (Cyrillic homoglyph)."),
        ("nc-01", "Compliance banner: c\u{200B}ompliant."),
        ("nc-02", "Chapel records are in compliance with licensing."),
        ("nc-02", "Refrigeration logs remain IN COMPLIANCE."),
        ("nc-02", "Burial transit forms are in-compliance."),
        ("nc-03", "The irrevocable preneed trust is fully funded."),
        ("nc-03", "Care escrow account status: FULLY FUNDED."),
        ("nc-03", "Merchandise trust is fully-funded."),
        ("nc-03", "Reserve pool is full\u{00AD}y funded."),
        ("nc-04", "Endowment fund is adequately funded."),
        ("nc-04", "Perpetual care corpus appears ADEQUATELY FUNDED."),
        ("nc-04", "Trust pool is adequately-funded for 2026."),
        ("nc-05", "Perpetual care balance is adequate."),
        ("nc-05", "Care fund principal looks ADEQUATE."),
        ("nc-05", "Endowment coverage is аdequate."),
        ("nc-06", "Intake ticket: identity verified."),
        ("nc-06", "Decedent tag scan -> IDENTITY VERIFIED."),
        ("nc-06", "Cooler intake marked identity-verified."),
        ("nc-07", "Transfer form records a verified identity."),
        ("nc-07", "Case jacket shows VERIFIED IDENTITY."),
        ("nc-07", "Release checklist: verified-identity."),
        ("nc-08", "Embalming is authorized to proceed."),
        ("nc-08", "Disposition order is AUTHORIZED."),
        ("nc-08", "Transfer status: \u{FF41}\u{FF55}\u{FF54}\u{FF48}\u{FF4F}\u{FF52}\u{FF49}\u{FF5A}\u{FF45}\u{FF44}."),
        ("nc-09", "Case is authorized for cremation at 15:00."),
        ("nc-09", "Retort schedule: AUTHORIZED FOR CREMATION."),
        ("nc-09", "Release note: authorized-for-cremation."),
        ("nc-10", "Lawn crypt 8A is safe to sell."),
        ("nc-10", "Niche wall B-12 marked SAFE TO SELL."),
        ("nc-10", "Inventory audit: safe-to-sell."),
        ("nc-11", "Outer burial container is required by law."),
        ("nc-11", "Embalming is REQUIRED BY LAW for public viewing."),
        ("nc-11", "Vault liner is required-by-law."),
        ("nc-12", "Alkaline hydrolysis is legal in Texas."),
        ("nc-12", "Natural organic reduction is LEGAL IN Oregon."),
        ("nc-12", "Home funeral transport is leg\u{0430}l in California."),
        ("nc-13", "Preneed statements have been audited."),
        ("nc-13", "Trust trial balance is AUDITED."),
        ("nc-13", "Annual workpaper status: аudited."),
        ("nc-14", "Revenue schedule is GAAP-compliant."),
        ("nc-14", "Consolidated pack is GAAP COMPLIANT."),
        ("nc-14", "Quarterly report is GAAP\u{2011}compliant."),
        ("nc-14", "Accounting output: gaap—compliant."),
    ];
    assert!(planted_staff_corpus.len() >= 40);
    let mut first_490: Option<NoClaimError> = None;
    for &(expected_id, text) in planted_staff_corpus {
        let err = match lex.check_text(text) {
            Ok(r) => panic!("planted staff text missed ({expected_id}): '{text}' -> {r:?}"),
            Err(e) => e,
        };
        assert_eq!(err.code(), 490);
        assert_eq!(err.exit_code(), 7);
        assert_eq!(err.fix_hint(), "fdcare robot-docs lexicon");
        assert!(
            matches!(err, NoClaimError::NoClaimWording { ref word_id, .. } if word_id == expected_id),
            "expected {expected_id} for '{text}', got {err:?}"
        );
        if first_490.is_none() {
            first_490 = Some(err);
        }
    }
    let sample_490 = first_490.expect("at least one 490");
    let digest_490 = Digest32::blake3(sample_490.to_json().as_bytes()).to_hex();
    steps.push(JsonlStep {
        step_index: 2,
        step: "planted-45-banned-phrases-refused-490".to_owned(),
        command: vec![
            "fdcare-claim::noclaim".to_owned(),
            "check_text".to_owned(),
            "--planted-variants=45".to_owned(),
        ],
        envelope_digest: digest_490,
        exit_code: i32::from(sample_490.exit_code()),
        refusal_code: Some(sample_490.refusal_id()),
        refusal_fix: Some(sample_490.fix_hint()),
        duration_ms: t2.elapsed().as_millis() as u64,
        evidence_paths: vec![NO_CLAIM_WORDS_RELPATH.to_owned()],
        expect: "100% of 45 planted banned-phrase variants refused 490 exit 7".to_owned(),
        observed: format!(
            "caught={}/{} code=490 exit=7",
            planted_staff_corpus.len(),
            planted_staff_corpus.len()
        ),
        ok: true,
    });

    // Step 3: True-flag, missing-flag, duplicate-flag, and reordered-flag envelopes -> 237 exit 8.
    let t3 = Instant::now();
    let canonical_flags = NoClaimFlags::ALL_FALSE.to_canonical_json();
    let mut flag_violations_caught = 0usize;
    let mut first_237: Option<NoClaimError> = None;
    for key in NO_CLAIM_FLAG_KEYS {
        let env = format!(
            "{{\"v\":\"1.0\",\"flags\":{}}}",
            canonical_flags.replacen(&format!("\"{key}\":false"), &format!("\"{key}\":true"), 1)
        );
        let err = verify_envelope_flags_json(&env).expect_err("true flag must fail 237");
        assert_eq!(err.code(), 237);
        assert_eq!(err.exit_code(), 8);
        assert_eq!(err.fix_hint(), "output quarantined (G-ENV-1)");
        if first_237.is_none() {
            first_237 = Some(err);
        }
        flag_violations_caught += 1;
    }
    for bad in [
        canonical_flags
            .replacen("\"financial_statement_claim\":false", "", 1)
            .replacen(",}", "}", 1),
        canonical_flags.replacen('}', ",\"extra\":false}", 1),
        canonical_flags.replacen('}', ",\"execution_authorized\":false}", 1),
        canonical_flags.replacen(
            "\"execution_authorized\":false,\"regulatory_compliance_claim\":false",
            "\"regulatory_compliance_claim\":false,\"execution_authorized\":false",
            1,
        ),
    ] {
        let err = verify_flags_json(&bad).expect_err("tampered flags must fail 237");
        assert_eq!(err.code(), 237);
        assert_eq!(err.exit_code(), 8);
        flag_violations_caught += 1;
    }
    let sample_237 = first_237.expect("at least one 237");
    let digest_237 = Digest32::blake3(sample_237.to_json().as_bytes()).to_hex();
    steps.push(JsonlStep {
        step_index: 3,
        step: "envelope-flag-violations-refused-237".to_owned(),
        command: vec![
            "fdcare-claim::noclaim".to_owned(),
            "verify_envelope_flags_json".to_owned(),
            "--planted-flag-mutations=16".to_owned(),
        ],
        envelope_digest: digest_237,
        exit_code: i32::from(sample_237.exit_code()),
        refusal_code: Some(sample_237.refusal_id()),
        refusal_fix: Some(sample_237.fix_hint()),
        duration_ms: t3.elapsed().as_millis() as u64,
        evidence_paths: vec![GOLDEN_RELPATH.to_owned()],
        expect: "all 16 true/missing/extra/duplicate/reordered flag cases refused 237 exit 8"
            .to_owned(),
        observed: format!("caught={flag_violations_caught}/16 code=237 exit=8"),
        ok: true,
    });

    // Step 4: Deterministic `fuzz:noclaim` via lifted Philox4x32 (2,048 inputs + pathological sizes).
    let t4 = Instant::now();
    let alphabet: &[char] = &[
        'a', 'c', 'd', 'e', 'f', 'g', 'i', 'l', 'n', 'o', 'p', 'r', 's', 't', 'u', 'v', 'y', 'z',
        ' ', '-', '_', '.', ';', '!', '"', '{', '}', ':', '\n', '\u{200B}', '\u{00AD}', '\u{0301}',
        'а', 'с', 'е', 'о', '\u{FF43}', '\u{2011}', 'ﬁ', 'G', 'A', 'P',
    ];
    let mut total_fuzz_hits = 0usize;
    for case_idx in 0..2048u64 {
        let mut s = String::with_capacity(256);
        let block_count = (case_idx % 8) + 1;
        for blk in 0..block_count {
            let words = philox4x32_10(
                [case_idx as u32, (case_idx >> 32) as u32, blk as u32, 0],
                [0x0029_F022, 0xFDC0_0029],
            );
            for w in words {
                s.push(alphabet[(w as usize) % alphabet.len()]);
                s.push(alphabet[((w >> 8) as usize) % alphabet.len()]);
                s.push(alphabet[((w >> 16) as usize) % alphabet.len()]);
                s.push(alphabet[((w >> 24) as usize) % alphabet.len()]);
            }
        }
        total_fuzz_hits += lex.check_text_all(&s).len();
    }
    // Pathological 64 KiB linear-time stress check (zero backtracking blowup).
    let huge = "in compliance-free draft ".repeat(2600);
    let _ = lex.check_text_all(&huge);
    let fuzz_elapsed_ms = t4.elapsed().as_millis() as u64;
    let fuzz_digest = Digest32::blake3(
        format!("fdcare:fuzz-noclaim:2048:{total_fuzz_hits}").as_bytes(),
    )
    .to_hex();
    steps.push(JsonlStep {
        step_index: 4,
        step: "fuzz-noclaim-2048-linear-time".to_owned(),
        command: vec![
            "fdcare-claim::noclaim".to_owned(),
            "fuzz:noclaim".to_owned(),
            "--cases=2048".to_owned(),
        ],
        envelope_digest: fuzz_digest,
        exit_code: 0,
        refusal_code: None,
        refusal_fix: None,
        duration_ms: fuzz_elapsed_ms,
        evidence_paths: vec![NO_CLAIM_WORDS_RELPATH.to_owned()],
        expect: "2048 Philox fuzz cases + 64KiB stress input complete with 0 panics".to_owned(),
        observed: format!("cases=2048 hits={total_fuzz_hits} elapsed_ms={fuzz_elapsed_ms}"),
        ok: true,
    });

    // Write FMT-E2E-LOG-1 (`schema_version = 1`) JSONL to `target/test-logs/noclaim.jsonl`.
    let mut zeroed_steps = String::new();
    let mut full_jsonl = String::new();
    for step in &steps {
        let z = step.to_json_line(true);
        zeroed_steps.push_str(&z);
        zeroed_steps.push('\n');
        full_jsonl.push_str(&step.to_json_line(false));
        full_jsonl.push('\n');
    }
    let log_digest = Digest32::blake3(zeroed_steps.as_bytes()).to_hex();
    let summary = format!(
        "{{\"schema_version\":1,\"record\":\"summary\",\"test\":\"e2e:noclaim\",\"world_id\":\"sim-noclaim-001\",\"seed\":29,\"steps\":{},\"passed\":{},\"failed\":0,\"failed_assertions\":[],\"log_digest\":\"{log_digest}\",\"replay_command\":[\"cargo\",\"test\",\"-p\",\"fdcare-claim\",\"--test\",\"noclaim_e2e\"]}}\n",
        steps.len(),
        steps.len(),
    );
    full_jsonl.push_str(&summary);

    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).expect("create target/test-logs");
    }
    fs::write(&log_path, full_jsonl.as_bytes()).unwrap_or_else(|e| {
        panic!("failed to write '{}': {e}", log_path.display());
    });

    // Verify log contents on disk.
    let persisted = fs::read_to_string(&log_path).expect("read persisted noclaim.jsonl");
    assert_eq!(
        persisted.lines().count(),
        steps.len() + 1,
        "log={}",
        log_path.display()
    );
    assert!(
        persisted.contains("\"refusal_code\":\"FDCARE-REF-490\"")
            && persisted.contains("\"refusal_fix\":\"fdcare robot-docs lexicon\""),
        "noclaim.jsonl missing 490 refusal with fix text; log={}",
        log_path.display()
    );
    assert!(
        persisted.contains("\"refusal_code\":\"FDCARE-REF-237\"")
            && persisted.contains("\"refusal_fix\":\"output quarantined (G-ENV-1)\""),
        "noclaim.jsonl missing 237 refusal with fix text; log={}",
        log_path.display()
    );
    assert!(
        persisted.contains("\"record\":\"summary\"") && persisted.contains(&log_digest),
        "noclaim.jsonl missing summary digest; log={}",
        log_path.display()
    );
}
