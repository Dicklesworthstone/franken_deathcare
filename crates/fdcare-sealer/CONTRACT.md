# CONTRACT — `fdcare-sealer`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Out-of-process security boundary holding sealed world truth, RNG seeds, scorer secrets, synthetic
  canaries, `WorldDecedentKey` mappings, and Sim `HumanActModel` personas under a dedicated OS user account so agent
  processes cannot inspect or tamper with evaluation truth (ADR-GYM-03, ADR-SCOPE-04, INV-P1).
- **Layer:** `B` (security-boundary binary; plan §30.5). Std-only; depends only on S0 (`fdcare-core`, which is itself
  std-only with zero external crates); nothing in the workspace may depend on `fdcare-sealer`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 empty bin shell; BD-010 implements `FMT-SEALER-1` v1 framing, canonical hand-written
  codecs, isolated OS peer-uid verification, dual Unix sockets, `G-SEAL` refusal `618`, and `doctor` diagnostics;
  BD-052 adds `fdcare_sealer::decedent_gen` synthetic decedent generator — ids and counts only — and the
  `audit:decedent-gen` schema-allowlist auditor).

## Owns and Does Not Own

- **Owns:** `fdcare-sealer` binary (`serve`, `doctor`, `health`, `episode`, `decedent-gen`), `FMT-SEALER-1` Unix-socket frame server (client
  socket `0660` group `fdcare` and admin socket `0600` sealer uid only), isolated peer-uid FFI (`SO_PEERCRED` on
  Linux, `getpeereid` on macOS — the sole `unsafe` call in the crate), `G-SEAL` separation enforcement (`618`),
  state directory (`0700`), opaque M0 episode handles, M0 `HumanAct` `Pending` stub, deterministic Sim synthetic
  decedent generation (`fdcare_sealer::decedent_gen`, `FMT-SYNDEC-1` v1, ids and counts only per `OPEN-GYM-9`),
  the `audit:decedent-gen` schema-allowlist auditor, and (in later milestones) sealed truth, seeds, scorer secrets,
  canaries, and Sim `HumanActModel`.
- **Does not own:** Policy evaluation harness (`fdcare-gym`), production authority (`fdcare-authd`, M2), async runtime
  (`fdcare-runtime`, stays std-only synchronous), or CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Protocol `FMT-SEALER-1` (frozen v1, BD-010):**
  - Section-12.4 `Frame` (`fdcare_sealer::frame`): `len: u32` LE (`6 <= len <= 1_048_576`, exact 1 MiB ceiling),
    `body: [u8; len]` beginning with magic `b"FDCR"` and `version: u16` LE (`1`), followed by the hand-written
    canonical payload (never `serde`), and `crc32c: u32` LE (Castagnoli CRC-32C over `body`).
  - Canonical messages (`fdcare_sealer::protocol`): `WireMessage::{ClientCall, AdminCall, Reply}`,
    `SealerClientCall::{Estimate, Commit, Status, Receipt, Episode(Open|Close), HumanAct, CanaryScan, Health}`,
    `SealerAdminCall::{CampaignOpen, CampaignClose}`, `SealerReply::{Quote, Admitted, Status, Receipt, Episode,
    HumanAct, Canary, Health, Admin, Refused}`, `SealerRefusal`, `EpisodeHandle` (opaque, no seed), `HumanActOutcome`,
    `CanaryVerdict` (never names the canary).
  - Peer credentials (`fdcare_sealer::peer_cred`): `PeerCred { uid, gid, pid }` via one audited FFI call
    (`SO_PEERCRED` on Linux, `getpeereid` on macOS).
  - Socket server & doctor (`fdcare_sealer::socket`): `SocketKind::{Client, Admin}`, `SeparationConfig`,
    `DoctorReport` (reports uids, socket modes, group, state-dir mode, protocol version — never secrets),
    `verify_peer_for_socket`, `verify_peer_for_socket_with_gid`, `SealerState` (`handle_unix_stream`,
    `handle_unix_stream_with_gid`), `SealerServer`.
- **Synthetic Decedent Record Format `FMT-SYNDEC-1` (frozen v1, BD-052, `OPEN-GYM-9`):**
  - Module `fdcare_sealer::decedent_gen` (`#![forbid(unsafe_code)]`, std-only + `fdcare-core` only):
    - `SyntheticDecedentRecord`: agent-visible Sim decedent strictly restricted to 11 allowlisted fields — opaque S0
      identifiers (`TenantDecedentKey`, `TenantPartyKey`, `CaseId`, `RemainsUnitId`, `TagDigest`, `SiteId`,
      `OriginId`, `OccurrenceId`), S0 `AnchorRef` (`record_anchor`), and `CountCell` counts (`remains_unit_count`,
      WONDER-release-validated `cohort_cell_count`). Zero names, zero calendar dates, zero T3-sourced attributes,
      zero relationship-to-interred attributes, zero free text, and zero `WorldDecedentKey` leakage.
    - Wire codec `FMT-SYNDEC-1`: hand-written LE canonical bytes (`b"FDSD"`, version `u16 = 1`, followed by canonical
      encodings of the 11 allowlisted fields, embedding `FMT-SUPP-CELL-1` for `CountCell` fields; never `serde`).
    - `SealedSyntheticDecedent`: sealer-internal pairing of private `WorldDecedentKey` (`INV-P1`) and
      `SyntheticDecedentRecord`, stripped via `into_agent_record()` before crossing the sealer boundary.
    - `DecedentGenConfig` (redacted `Debug` on raw seeds/salts/secrets) and `SyntheticDecedentGenerator`:
      deterministic generator keyed strictly from lifted `L-03` Philox4x32-10 (`fdcare_core::lift::philox`) over
      6 disjoint logical streams (`ADR-DET-02`) and `L-01` BLAKE3 (`fdcare_core::lift::hash`), zero OS entropy.
    - `ALLOWLISTED_FIELD_SPECS`, `AllowedFieldKind`, `FieldValue`, `AuditableRecord`, `audit_record`,
      `AuditDecedentGenParams`, `AuditSourceDigests`, `DecedentGenAuditReport`, `run_audit_decedent_gen`,
      `DecedentGenRefusal`, `DecedentGenTraceEvent`, `DecedentGenTraceSink`: mechanical schema-allowlist auditor and
      `N >= 1,000`-seed audit harness writing non-PII JSONL to `target/test-logs/decedent-gen.jsonl`.
- **M0 skeleton behaviour:** `Health` returns `Health { version: 1 }`; `Episode(Open|Close)` manages opaque handles
  (no seed), and an `Open` whose world selector names a Real lane (`protocol::is_real_world_id`, the same forms the
  CLI and `decedent-gen` refuse) is refused `FDCARE-REF-325` after peer and frame authentication and before an
  episode id is taken or the open set changes; `HumanAct` returns `HumanActOutcome::Pending`; all other properly authenticated calls on their matching
  socket return typed `FDCARE-REF-524` (`NotOnAllowlist` / capability unavailable in M0).
- **Local socket probe:** `fdcare-sealer episode --client-socket <PATH> --task <TASK> --world <WORLD-ID>` sends
  `Health`, then `Episode(Open)`, then `Episode(Close)` for any handle it receives, so it leaves no episode open.
  It prints one JSON line with the observed protocol version, the stage, and the episode id or the refusal's
  code, exit and fix (never token material; the reason goes to stderr), and exits with the refusal's exit code.
- **Determinism class:** `BitwisePortable` (`Exact`) deterministic canonical frame encoding, keyed BLAKE3 opaque
  handles, and `L-03` Philox4x32-10 / `L-01` BLAKE3 synthetic decedent generation (identical seed yields byte-identical
  `FMT-SYNDEC-1` output across runs and ISAs).

## Invariants and Guards

- **INV-P1 / ADR-SCOPE-04 / `G-SEAL`:** Runs under a separate OS user (`fdcare-sealer`), with state dir mode `0700`
  owned by the sealer uid, client socket mode `0660` (group `fdcare`), and admin socket mode `0600` (sealer uid only).
  Rejects client connections whose peer uid equals the sealer uid (`618`) or whose peer gid disagrees with configured
  `--client-gid` (`618`), rejects admin connections from any uid
  other than the sealer uid (`618`), rejects wrong-socket calls in both directions (`618`), refuses symlinks and
  non-socket paths during bind and `doctor` inspection (`618`), and rejects oversize
  (`> 1 MiB`), truncated, bad-CRC, bad-magic, or unsupported-version (`!= 1`) frames (`618`) with bounded allocation.
- **OPEN-GYM-9 / INV-ID-1 / INV-ID-2 / INV-ID-4 / INV-SUP-2 (ids-only synthetic decedents):**
  `SyntheticDecedentRecord` carries strictly allowlisted opaque S0 ids, `AnchorRef`, and `CountCell` fields (verified
  by `compile_fail` doctests `E0609`/`E0277`, mechanical `audit_record` on every generated record, and
  `audit:decedent-gen` over `N >= 1,000` seeds with planted negative mutations). `WorldDecedentKey` never enters
  `SyntheticDecedentRecord` (`618`). `cohort_cell_count` enforces WONDER `[0, 9]` suppression (`INV-SUP-2`).
- **Static non-leakage:** No `SealerReply` variant, `SyntheticDecedentRecord`, or trace event contains seeds, truth
  members, sealed `H`, `WorldDecedentKey`, persona parameters, personal data, or canary answers; keys and salts are
  never logged.
- **INV-P3:** Never mints Shadow or Real `HumanAct` tokens (Sim `HumanActModel` only).
- **INV-P8:** Agent actions never represent reserved human acts; only `HumanActModel` mints Sim human acts.
- **Operator OS-user provisioning (agents NEVER run `sudo`):**
  - *Linux (`x86_64-linux`):* operator runs `sudo groupadd --system fdcare`,
    `sudo useradd --system --no-create-home --shell /usr/sbin/nologin --gid fdcare fdcare-sealer`, adds the agent
    account to group `fdcare`, and creates `/var/lib/fdcare-sealer` owned by `fdcare-sealer:fdcare` mode `0700`.
  - *macOS (`aarch64-darwin`):* operator creates role group `fdcare` and daemon user `_fdcare_sealer` via `dscl`,
    adds the agent account to `fdcare`, and runs `fdcare-sealer serve` as a `launchd` daemon under `_fdcare_sealer`
    with state dir mode `0700`.
  - *Unprivileged CI/dev stand-in (`e2e:sealer-separation`):* when tests run under a single unprivileged non-root OS
    account without `sudo`, `e2e:sealer-separation` tests (a) real same-uid `SO_PEERCRED`/`getpeereid` rejection
    (`618`) on the live client socket and (b) a clearly labeled unprivileged stand-in (`sealer_uid = current_uid + 1`)
    plus live OS `0o000` `PermissionDenied` probes for state-dir read and admin-socket connect, recorded explicitly in
    `target/test-logs/sealer-separation.jsonl`.
- **Layer invariant (§30.5):** Std-only closure; zero external crates; zero `asupersync` dependency; zero reverse
  dependencies from any other crate in main or satellites; single audited `unsafe` FFI module (`peer_cred`);
  `decedent_gen` enforces `#![forbid(unsafe_code)]`.

## Refusals with Exit and Fix

- `FDCARE-REF-215` (`PiiInRegister`, exit 7): any name-like/direct PII field, calendar date field, non-allowlisted
  field, missing required id field, or free-text value in an allowlisted id/`AnchorRef` slot on a synthetic decedent
  record; fix: ``write the `TenantDecedentKey` only; personal data stay in the tenant vault (INV-P10)``.
- `FDCARE-REF-248` (`InvalidInput`, exit 3): empty `site_pool`/`origin_pool`, `max_units_per_decedent == 0`,
  unsuppressed WONDER `cohort_cell_count`, or malformed/truncated/bad-magic/bad-version/trailing-byte `FMT-SYNDEC-1`
  payload; fix: `supply valid non-empty atlas id pools and canonical FMT-SYNDEC-1 bytes`.
- `FDCARE-REF-257` (`ExcludedT3SourceBlocked`, exit 7): any T3-sourced attribute (`obituary`, `findagrave`, `legacy_com`,
  `FieldValue::T3Sourced`, etc.) on a synthetic decedent record; fix: ``Drop T3 source; inspect `fdcare data gaps` ``.
- `FDCARE-REF-325` (`Real closed`, exit 7): any request for a Real lane, from `decedent-gen --world-id` and from an
  episode `Open` on the client socket; fix: `fdcare world list`.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): unauthorized reserved-act attempt; fix:
  `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-472` (`RelationshipToInterredAttribute`, exit 7): any relationship-to-interred / kinship / next-of-kin
  attribute on a synthetic decedent record; fix: `Use physical tier attributes only`.
- `FDCARE-REF-524` (`NotOnAllowlist` / capability unavailable at M0, exit 8): authorized call for a post-M0 sealer
  capability (`Estimate`, `Commit`, `Status`, `Receipt`, `CanaryScan`, `CampaignOpen`, `CampaignClose`) in the M0
  skeleton; fix: `wait, or draft an amendment`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): any crate depending on `fdcare-sealer` or sealer depending on E/U/T;
  fix: `move the type down`.
- `FDCARE-REF-618` (`Sealer separation absent`, exit 7): missing OS-user separation, peer-uid check failure
  (sealer uid on client socket or non-sealer uid on admin socket), wrong-socket call in either direction, socket/dir
  mode or group mismatch, invalid `FMT-SEALER-1` frame (oversize, truncated, CRC mismatch, bad magic, version
  `!= 1`, malformed canonical body), or sealer-only `WorldDecedentKey`/seed secret leaking into a synthetic decedent
  record; fix: `fdcare doctor --component sealer`.

## No-Claims

- Process isolation defends against in-process and same-account tampering; it does not defend against a compromised
  root/host administrator. Sim `HumanActModel` outputs never certify real-world human compliance (§S12 flags constant
  false). Unprivileged single-uid test stand-ins prove protocol/guard behaviour and are never represented as real
  two-account OS isolation. Synthetic decedent generation produces opaque Sim identifiers and counts only; it does not
  generate demographic microdata, names, birth/death dates, or real-person proxies (`OPEN-GYM-9`). Internal use only
  through M4 (ODR-07).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None (std-only; links `fdcare-core` S0 only).
- **Lifts & analogues:** `A-05` (`fmine-gen/src/seal.rs` Pattern analogue only, upgraded to process boundary per
  INV-P1; no lifted code); consumes `L-01` (`fdcare_core::lift::hash` BLAKE3) and `L-03` (`fdcare_core::lift::philox`
  Philox4x32-10) via S0 `fdcare-core` for deterministic synthetic decedent generation and `audit:decedent-gen`.

## Verbs and Gates

- **Verbs:** None directly (binary `fdcare-sealer` on M0 allowlist; queried over Unix socket).
- **Gates & Audits:** `GATE-TOOLCHAIN-01`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-SEAL-01`
  (re-run at every milestone), and `audit:decedent-gen` (`gate_records/AUDIT-DECEDENT-GEN.toml`, log
  `target/test-logs/decedent-gen.jsonl`).

## Split or Retirement Condition

- **Permanent security-boundary binary:** Never merged back into `fdcare-gym` or `fdcare-runtime`. Production Shadow
  authority is a separate M2 binary (`fdcare-authd`), not a split of `fdcare-sealer`.
