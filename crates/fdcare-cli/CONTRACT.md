# CONTRACT — `fdcare-cli`

## M0 statute-source diagnostics (BD-047)

`fdcare doctor --component law_pack [--limit N] [--cursor N]` loads the law editions and watched source rows
from `FDCARE_REGISTRIES_DIR` (the checked-in registry by default). With `FDCARE_LAW_SNAPSHOT_ROOT` it reads the
native snapshotter's `snapshot_history.jsonl`, checks each selected immutable manifest's exact canonical JSONL
bytes and capture date, and verifies its CAS bytes
against SHA-256 and BLAKE3. Current V2 observations must also bind their rights lineage to the exact
registered source ID and URL; coherent catalog or edition substitution cannot relabel existing evidence.
V1 manifests retain their historical lineage and identities. Without that variable it reads the existing BD-005 Texas archive as historical evidence;
it does not fetch sources or upgrade the archive's original Unconfirmed terms or Synthetic/Assumed editions.
Historical archive bytes prove original-text replayability only. Without a new source observation, the
current capture is `Missing` and the diagnostic is degraded; reading the archive does not reset cadence.

The bounded, certificate-verified FMT-ENV-1 response lists original and current source digests, capture times,
and capture provenance (`HistoricalArchive`, `Captured`, `OperatorProvided`, `Fixture`, or `Missing`),
per-row cadence, missing/overdue captures, and original-text replayability. Changes and gaps produce degraded
exit 4; the live verification report is composed alongside source health as described below; malformed editions refuse 110, missing source bindings/files 250, corruption or unsafe paths 251,
excluded source rows 257, bad arguments 346, and unavailable clock 248. Lists paginate in edition/source order.
Reads reject symlinks, traversal, oversized inputs, future observations and inconsistent capture dates.
The law diagnostic records the UTC invocation time to microsecond precision before loading the
registries. Source freshness, the envelope's `as_of` and the edition verification date all use
that instant, even if the read crosses midnight. An explicit `SOURCE_DATE_EPOCH` selects exact
whole seconds. Evidence captured after the invocation belongs to a later read.
Both the native manifest and the host build of `web/wasm/fdcare` resolve the defaults from the same
checkout, independent of the working directory. The law readers reject empty or non-Unicode registry
and snapshot paths. A missing or invalid operator selection never triggers a retry with the defaults.
Compiling the CLI for WASI supplies no filesystem access to the checkout.
Source text is never returned. There is no source capture,
edition verification, automatic review, Shadow packet invalidation, or other state-changing effect.

Tests exercise unchanged/changed/restored three-source editions, missing latest captures, byte corruption,
pagination and symlink refusal through the real CLI, with all invented source bytes labelled as fixtures.

## M0 law reads and exact evaluation (BD-308)

The three active read verbs load the persisted edition tree, coverage map, reserved-act rows and
kernel registry from `FDCARE_REGISTRIES_DIR` (the checked-in directory by default). They require
a bound world. M0 admits Sim; Replay and Shadow retain their M1/M2 binding gates, and Real remains
closed with 325. Reading a Synthetic or Assumed edition preserves that label and does not provide
independent verification, regulatory compliance, payment authority or execution authority.

An explicit `--json` before the option terminator selects sealed FMT-ENV-1 refusals even when
a missing or duplicate value option occurs earlier. Positional text after `--` and attached
values such as `--topic=--json` do not change the output format.

- `rules show --jur J --topic T [--date YYYY-MM-DD]` resolves the governing edition, retaining
  its citations, effective interval, verification horizon, lifecycle status, kernel closure,
  aspect classifications and KAT references. The published topics `preneed`, `holding` and `waiting`
  also accept the plan's longer names: `preneed-deposit` and `preneed-refund`, `holding-clock`, and
  `waiting-period`. Imported citation prose is fenced under `x-fdcare-untrusted.citations`.
  Unknown topics/options refuse 346; the refusal of a misspelt topic carries a runnable command
  with the nearest topic that has an edition in that jurisdiction. `ftc-civil-penalty` belongs to
  a later milestone and refuses 524 (exit 8). Stale dates refuse 114
  (exit 6); a future AdoptedScheduled edition refuses 117 (exit 3).
- `rules coverage --jur J [--as-of YYYY-MM-DD] [--limit N] [--cursor TOKEN]` reports
  verified/total editions and Computable, Reserved and Indeterminate aspect counts per topic.
  It resolves the stored coverage document. A source-backed expected key set detects missing
  rows without repairing them: deleting a row leaves that aspect Indeterminate(RowMissing).
  Before offering Computable coverage, the exact loaded source edition must also admit the query
  date and world: Draft remains Sim-only, Superseded refuses current Shadow with 114, and scheduled
  commencement retains 117. The stored row/digest stays authoritative; lifecycle checks never
  regenerate missing rows. Pure policy tests cover later-world semantics while CLI M0 gates remain.
  An unsupported jurisdiction remains Indeterminate(JurisdictionUnsupported). The actual complete
  reserved-act registry is included with basis/persona metadata and zero executing verbs.
- `rules evaluate --edition ID --inputs DIGEST [--limit N] [--cursor TOKEN]` verifies an
  immutable CAS input in the bound world's authenticated, read-only partition, checks the edition
  date and persisted computable coverage row, and invokes the registered exact Texas preneed
  kernel through the production runtime cancellation/work-budget bridge. It returns retention,
  deposit allocation, cancellation refund, trust payout and seller funding, with edition,
  input, output and kernel-closure digests. It never writes a ledger row or pays a refund.

Evaluation uses the existing `FDCARE_STORE_ROOT`, `FDCARE_STORE_KEYS` and `FDCARE_TENANT`
partition configuration. `--inputs` is exactly a 64-character lowercase CAS digest; a file
path or inline input document is refused. The verified blob must contain this strict TOML schema:

```toml
schema = "fdcare.rules_inputs/1"
edition = "US-TX-PRENEED-2026-SYNTH"
as_of = "2026-12-01"
currency = "USD"
contract_price_minor = "1000000"
payments_minor = ["1000000"]
earnings_minor = "60000"
cancellation = "PurchaserStandard"
```

All monetary inputs are canonical, non-negative decimal strings in USD cents; calculation uses
the existing i128 Money/rational kernel with its declared rounding sites. The cancellation enum
also admits `PurchaserFirstYear` and `SellerSolicited`. Unknown or missing fields, floats,
noncanonical numbers, mismatched edition/currency, empty payments and more than 256 payments refuse
346. The input body is bounded to 64 KiB and at most one canonical 4 MiB-format chunk. A bounded
CAS read enforces actual file/allocation limits, declared total, and chunk count before traversal
or hashing oversized bodies; exceeding those limits refuses 346. Corruption retains 235. Raw and
chunked inputs still require verified digests and exact total length. Exact integer totals outside binary64's contiguous
integer range refuse 107 instead of silently rounding a typed envelope claim.

Results live under `data.rules`; monetary totals additionally carry typed `data.claims`.
All 12 no-claim flags remain false. Missing coverage or kernel parameters produce degraded exit 4
with an Indeterminate result and no numeric claims. Synthetic editions outside Sim remain
Indeterminate at the law-kernel boundary. Coverage rows and payment schedules use bounded pages;
continuation cursors bind to the query, world and registry/input/output digests, so a changed
snapshot or different input cannot reuse an earlier cursor.

The live `doctor` law-pack probe observes verifier-state counts, edition dates, exact
KAT receipts and persisted coverage completeness. It executes the loaded preneed edition's
declared KATs and compares both minor-unit outcomes and output digests; KAT-DC-08 and KAT-DC-09
must be present. Passing those arithmetic checks does not promote an edition to Verified.
The detailed `doctor --component law_pack` response composes this report in
`data.doctor.verification` with the existing capture/history checks.
`source_status` retains the independently observed source health. Either degraded source
health or a non-healthy verification report makes the combined command exit 4.

Focused CLI tests use actual filesystem partitions and CAS objects, check the $9,300 and $1,800
known answers against the persisted KAT digests, exercise coverage deletion, strict inputs,
tampered CAS, stale/future/conflicting editions and admission guards, and compare every partition
byte before and after reads. Source/history tests retain their source-state assertions while
requiring the combined diagnostic to remain degraded for their Assumed/Synthetic editions.

## Purpose, Layer, Closure and Unlock

- **Purpose:** Primary operator and agent command-line surface (`fdcare` binary), rendering deterministic robot
  envelopes (`FMT-ENV-1`), `robot-docs`, `capabilities`, `why <code>` (`refusal explain`), triage output, and refusal
  messages with actionable fix hints from the active milestone verb registry (plan §11.5, §28).
- **Layer:** `U` (plan §30.5). Depends on layers below (`fdcare-core`, `fdcare-claim`, `fdcare-runtime`); never depends
  on layer B (`fdcare-sealer`, `fdcare-authd`) or layer T (`xtask`); carries no direct authority path.
  `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; BD-028 populates `why <code>` / `refusal explain <code>` and `robot-docs
  refusals|exit-codes`; BD-032 populates `doctor --component anchor`; BD-054 populates `fdcare-cli::envelope`
  (`FMT-ENV-1` v `"1.0"` + N−1 `"0.9"`, real computed `EpistemicSummary`, `BatchStream`, `ProtectedContinuation`,
  M0 seed-verb goldens, `fuzz:fmt-env-1`, and `GATE-ENV-DC-01`); BD-055 populates `fdcare-cli::verbs` (`FMT-VERBS-1`),
  `fdcare-cli::robot_docs` (all 12 §28.5 topics), `completions` (`bash`/`zsh`/`fish`), deterministic MCP
  tool-projection manifest (`mcp_projection.json`, zero `fdcare-mcp` crate at M0), `fuzz:fmt-verbs-1`, and
  `GATE-PARITY-DC-01`).

## Owns and Does Not Own

- **Owns:** `fdcare` binary, `fdcare-cli::envelope` library module (`FMT-ENV-1` codec/validator, real computed
  `EpistemicSummary`, `BatchStream`, `ProtectedContinuation`, M0 seed-verb golden corpus, and `fuzz:fmt-env-1`),
  `fdcare-cli::verbs` (`FMT-VERBS-1` single-source-of-truth registry loader, resolver, bash/zsh/fish completion
  generator, `< 80`-line help renderer with 4-line `AGENT/AUTOMATION` footer, `mcp_projection.json` generator,
  Damerau-Levenshtein edit-distance-1 diagnostics, and `fuzz:fmt-verbs-1`), `fdcare-cli::robot_docs` (all 12 §28.5
  topics generated strictly from registries), sealed `FMT-ENV-1` JSON output for every CLI verb (`why` with aliases
  `explain` / `refusal explain`, `robot-docs`, `completions`, `doctor --component anchor`), and non-PII structured
  CLI dispatch tracing (`FDCARE_TRACE_LOG`). The last line of each process is `cli_result`: its exit, whether
  help was asked for, the size of the output and the microseconds it took. Only with a non-empty `FDCARE_TRACE_KEY`,
  which test harnesses set, it also has BLAKE3 digests under that key: of the program's own path, of the arguments
  without `--json` and `--world`, and of the envelope's `data`; and `named`, the verbs of the next commands the
  answer offers and then of its refusal's fix, so a harness can check that each is an active command.
  A plain digest of a case id could be searched for. `state_before` and `state_after` digest, under the same key,
  the trees that `FDCARE_STORE_ROOT`, `FDCARE_INGEST_ROOT`, `FDCARE_ATLAS_ROOT`, `FDCARE_LAW_SNAPSHOT_ROOT` and
  `FDCARE_WORLD_CATALOG` name, by path, kind, content and link target (not mode or time), outside the measured
  microseconds; null when a file cannot be read or the roots hold more than 64 MiB or 20 000 entries. The session
  file of `world open` and a `--out` file lie outside them. `page` holds `limit_asked`, the `--limit` asked as a
  number (null without one or when it is not a number), `cursor`, whether a `--cursor` was given, and from the
  answer's page `limit` (null without a page) and `more`, whether it offers a further page. These are counts and
  flags, never argument values, and they let a harness tell the largest page, a continuation, a limit over the
  budget and a refused continuation apart.
- **Does not own:** Domain kernels (`fdcare-law`, `fdcare-world`, `fdcare-gym`), runtime internals (`fdcare-runtime`),
  sealed truth (`fdcare-sealer`), reserved human-act execution (`fdcare-authd`, M2), or MCP server crate
  (`fdcare-mcp`, M2 — absent at M0 per `GATE-SCOPE-01`).

## Public Types and Formats with Versions and Determinism Class

- **World context (BD-057, §27.5).** Set `FDCARE_WORLD_CATALOG` to the path of a UTF-8 TOML
  catalog with `schema = "fdcare.world_catalog/1"` and a `[[world]]` table per world. Each table
  has an `id` (for example, `"sim:W-demo"`) and a `data_hash` containing the 64 hexadecimal
  digits of its snapshot digest. An unset catalog lists zero available worlds.
  `fdcare world list --json` discovers admitted worlds. Set `FDCARE_SESSION` to the desired
  session file and run `fdcare world open sim:W-demo` to save that selection. `fdcare world show`
  resolves an explicit `--world`, then `FDCARE_WORLD`, then the saved session. Supply
  `--world` once. Repeating it refuses 346, even with the same ID. An explicit Real
  selector in any position refuses 325. Neither refusal changes the saved session. A changed snapshot
  digest requires reopening the world. Without a session file, `world open` selects context for
  its invocation only. Catalogs and sessions contain metadata and confer no authority.
  A world blocked at this milestone returns 524 (exit 8). Its recovery command lists admitted
  worlds without opening one. If `FDCARE_WORLD` or its fallback `FDCARE_WORLD_ID` would also
  block discovery, the command opens `world list --help` instead. Clear the rejected setting
  before listing worlds. Real requests remain closed (explicit 325, implicit 308).

- **Binary & M0 verbs (BD-028, BD-032, BD-054, BD-055):**
  - `FMT-VERBS-1` (`fdcare.verbs/1`, N−1 `fdcare.verbs/0`, BD-055, `fdcare_cli::verbs`): `VerbRegistry`, `VerbRow`,
    `VerbKind`, `LatencyClass`, `IdempotencyRule`, `DryRunMode`, `McpProjection`, `IdDiscoveryRule`, `Handle`,
    `VerbResolution`, `FlagCheck`, `damerau_levenshtein`, `verify_help_budget_and_footer`,
    `run_fmt_verbs_1_decoder_fuzz` (`fuzz:fmt-verbs-1`, registered in `registries/formats.toml`). Single source of
    truth generating CLI dispatch, `bash`/`zsh`/`fish` completions, root and per-verb `--help`, `robot-docs`, and
    `mcp_projection.json` with zero hand-kept verb list.
  - `fdcare why <code|interlock> [--json]` (aliases `explain`, `refusal explain`, printing canonical verb `'why'` to
    stderr): queries `RefusalCatalog` and `registries/interlocks.toml`, emitting sealed `FMT-ENV-1` envelopes under
    `--json`.
    `data.why.fix_cmd` holds a command only when the active verb set admits it. A registered fix that is not active yet
    appears as `planned_fix_cmd`. `robot-docs refusals --json` uses the same two fields and its text page marks such a
    fix `(not available yet)`.
  - `fdcare robot-docs <topic> [<target>] [--limit <n>] [--cursor <n>] [--json]` (`fdcare_cli::robot_docs`, BD-055):
    renders all 12 §28.5 topics (`guide` `< 80` lines + 4-line footer, `schema [<FMT|verb>]`, `exit-codes`,
    `refusals` paginated `<= 32,768 B`, `lexicon`, `interlocks`, `flags`, `autonomy`, `reserved-acts` listing all 41
    rows as `"agent prepares, human performs"`, `worlds`, `degraded`, `examples`) as sealed `FMT-ENV-1` envelopes.
    Suggested commands from `robot-docs` and `capabilities` retain `--json` and the bound
    world when present. When either list is truncated, run the first suggested command
    unchanged to read the next page at the same limit.
  - `fdcare completions <bash|zsh|fish> [--json]` (BD-055): generates deterministic shell completions from
    `registries/verbs.toml` (sealed `FMT-ENV-1` under `--json`).
  - `fdcare doctor --component anchor [--remote <url-or-path>] [--json]` (BD-032, sealed `FMT-ENV-1` in BD-055):
    verifies the threat-T9 precondition that the agent account has zero filesystem write permission and zero push
    credentials to the anchor remote; refuses with `FDCARE-REF-239` (exit `8`) on any write path or credential leak.
  - Orientation (BD-056, §28.5). Each of the four verbs is read-only, runs unbound and returns a sealed
    `FMT-ENV-1` envelope under `--json`. A non-healthy component or a source with no data gives `degraded`, exit `4`.
    - `fdcare doctor [--component C]`. Without `--component` it reports all 12 components in a fixed order: `sealer`,
      `separation`, `authd`, `fa_bridge`, `mcp_sidecar`, `mirrors`, `pins`, `registries`, `law_pack`, `edrs`,
      `clock_anchor` and `substrate`. Each is `healthy`, `degraded` or `unhealthy`, with its owner, fallback, refusal
      hint and action. The report also gives `fallbacks_active` and one `recommended_action`.
      - A probe reports `healthy` only for a check it ran in that process. The sealer probe sends an `FMT-SEALER-1`
        Health call to `FDCARE_SEALER_SOCKET`.
      - Components that are unconfigured, not admitted (`authd`, `fa_bridge` and `mcp_sidecar` are absent from
        `allow-M0`) or not wired (`edrs`) report `degraded` or `unhealthy` and name their owner.
      - `--component C` returns a single component with its facts. An unknown component refuses `346`, exit `2`, with
        an edit-distance-1 fix. `--component anchor` keeps the BD-032 contract above.
    - `fdcare triage [--focus ops|custody|authority|gym|all] [--actionable]`, also run by a bare `fdcare`:
      - Returns `data.context` (world or `unbound`, milestone, `data_hash`), `data.health` (`sealer`, `separation`,
        `authd`, `fa_bridge`, `mirrors`, `law_pack`) and `data.next_actions`.
      - `data.next_actions` always holds the five tiers in order: `custody`, `statutory_money_clocks`, `records`,
        `packets` and `other`.
      - Within a tier, items sort by microseconds left on their governing clock.
        Displayed `time_left_s` rounds down, so one microsecond overdue displays as `-1`.
      - `--focus` and `--actionable` move sources to `data.omitted_sources` and keep the tier order.
      - A source with no reader in this binary or world lists its reason, read from `registries/verbs.toml` (status,
        milestone, owning bead), and has no items. At M0 `due_forecasts` and `next` use
        the same verified ledger snapshot and time check as `forecast due`. Before the
        latest recorded upper bound across that snapshot, the source is unavailable
        (`248`). It contributes no IDs, score actions or queue link. At the bound,
        triage reports `data.context.forecast_as_of` and offers a JSON `forecast due`
        command for the entire queue, including when empty. It starts at position zero
        in registration order. The cursor pins the observation, world, tenant and anchor.
        Refusal `346` means to refresh triage. Focus outside the gym omits this source.
        With a bound, provisioned store, custody sources read one authenticated register projection:
        unknown custody, identity discrepancies, recorded clock breaches, transfer countersignature deadlines,
        estimated default holding deadlines, and other open discrepancies or objections.
        `data.context.custody_snapshot` binds these items to verified cell heads and projection digests.
        Its `heads` lists the operation journal and all five required register cells.
        A verified empty cell has null `seq` and `digest`, matching `ledger head`'s
        `empty_cells`. An unprovisioned cell makes the source unavailable.
        Its `state_digest_v2` also binds each unit's creation instant and optional recipient
        constraint without emitting the recipient. The existing `state_digest` remains
        available for version 1 comparisons. Neither grants disposition authority.
        When a provisional Sim holding limit was missed, `custody_digest_v3` matches the
        custody digest in `ops snapshot`. A single running interval gives one alert even
        after the breach is recorded. After cooling, the unresolved breach stays in
        `clock_breaches` with null `time_left_s`. Both `triage` and `next` offer the case read.
        Missing or corrupt evidence makes the sources unavailable, never successfully empty.
        Every custody action uses read-only `case show`. No read performs reconciliation.
        A conflicting tag observation raises `TAG-U-<unit>` on the case, custody board
        and operations snapshot. Triage and next link the identity alert to the affected
        case page. A stage-2 match clears the token interlock. A separate named discrepancy
        keeps its own ID and closure requirement. The alert exposes no tag or reading bytes.
        A unit alert opens the 16-row page containing that unit in its provider's case.
        An objection opens the first page, even before intake. These commands include
        the world, JSON mode, limit and cursor. Alerts on one page share a ranked action.
        A stale link returns `346` with a fresh case read. Refresh triage to locate the alert again.
        Default holding limits remain explicitly estimated and never determine the governing legal rule.
        Unknown custody retains its running holding deadline in triage, case show and ops snapshot.
        A late physical recovery leaves `case show` with a blocking `holding_breach` containing the
        provisional start, deadline, observation and limit. `ops snapshot` counts these unresolved
        breaches separately from running deadlines and binds them to the version 3 custody digest.
        Both reads retain the interlock after refrigeration. Neither grants clearance. The fields
        are absent for unaffected histories, including the frozen S0 envelopes.
        Large JSON queues fit the sealed envelope's byte budget while preserving source coverage,
        priority order, total counts and exact omitted counts.
    - `fdcare next [--count N]` (1 to 50, default 5) turns ranked triage items and orientation reads into typed
      `CommandTemplate`s. It proposes only active `read` or `explain` verbs and lists every rejected candidate.
      When the requested moves exceed the JSON byte limit, `data.next.moves` and
      `next_actions` keep the same ranked prefix. `data.next.moves_omitted` counts
      the remaining requested moves that would not fit. Text mode lists the full selection.
      `data.next.reserved_acts_proposed` is `"0"` (INV-P8).
    - `fdcare capabilities` lists:
      - `versions`, `allowlist_row`, `mandate: null` and the 12 claim flags, all `false`
      - the limits: 32,768 B envelope, 50/1,000 page, 30 s wait, 40 default MCP tools
      - exit codes and the context-only variables, which now include `FDCARE_SEALER_SOCKET`
      - only rows at or below the active allowlist row's verb ceiling
    - Unbound orientation verbs add `world list`/`world open` next actions.
    - Logs: `triage_rank`, `next_screen` and `doctor_probe` events go to `FDCARE_TRACE_LOG`. Gate evidence:
      `e2e:orientation-m0` (`target/test-logs/orientation-m0.jsonl`). The read-only ledger-head check logs to
      `target/test-logs/orientation-m0-readonly.jsonl`.
  - `FMT-ENV-1` (`v = "1.0"`, N−1 compatibility reader `v = "0.9"`, BD-054, `fdcare_cli::envelope`): `Envelope`,
    `EnvelopeBuilder`, `EpistemicSummary` (folded via `NL-1`, `NL-2`, `NL-5`, `NL-15` from real claims/coverage/evidence
    refs/Indeterminate counts; never caller-set), `EnvelopeClaim`, `EnvelopeWorld`, `EnvelopeAnchor`,
    `EnvelopeCertificate` (BLAKE3 tamper verification `235`), `EnvelopeRefusal` (registry-checked `recovery` + typed
    `CommandTemplate` `fix_cmd`/`alternatives`), `HoldItem`, `DeadlineItem`, `EffectState`, `ProtectedContinuation` &
    `ProtectedPager` (32-item & 32,768 B cap with `page.protected`, `next_actions[0]`, `protected_items_omitted`),
    `InvocationOutput` / `BatchStream` / `StreamItem` / `StreamSummary` / `BatchExecutor` (interruption detection,
    idempotent `--resume-after` by occurrence key, shell exit precedence `9 > 8 > 7 > 5 > 6 > 3 > 2 > 4 > 0`),
    `build_m0_seed_verb_envelopes`, `build_fmt_env_1_freeze_vectors`, and `run_fmt_env_1_decoder_fuzz`
    (`fuzz:fmt-env-1`, registered in `registries/formats.toml`).
- **Determinism class:** `Exact` deterministic serialization for identical invocation outputs and envelope digests.

### Reading the ledger and vintage captures

The operator provisions a world/tenant partition with `FilesystemStore::create` and appends
ingest captures to `CELL-TAPE`. For `fdcare tape status` and `fdcare tape show`, select the
cataloged world with `--world`, set `FDCARE_TENANT` to its tenant ID, and set
`FDCARE_STORE_ROOT` to the absolute store base. `FDCARE_STORE_KEYS` names a separate
operator-protected TOML file by absolute path. Its top-level entries map each provisioned
cell slug to its 64-hex-digit MAC key. The read-only store authenticates that exact key set,
partition identity, committed head, records and referenced capture bodies.

`fdcare tape status --source statcan-13-10-0768 --json` reports freshness at the current UTC
time. Set `SOURCE_DATE_EPOCH` to Unix seconds for reproducible reads. A selected stale or
empty lane gives exit 4 with its status and a sealed envelope. `fdcare tape show --source
cdc-wonder-1.02 --limit 10 --json` returns captures for both residence and occurrence lanes
in ledger order. Pass the returned `page.next_cursor` to `--cursor` with the same world,
tenant and source to continue. Captures carry vintage, snapshot identity and content,
terms, endpoint and manifest digests.

Both Tape reads check every provisioned cell and carry the full dependency-closed
anchor. An authentic older Tape head cannot stand in for an empty history if another
cell depends on a later capture (232). A time preceding a committed record's upper
bound, a capture or a release fails with 248, even outside the selected source or
page. Equality is allowed. Tape freshness describes capture age. Use `data status`
to check original release age and retained terms.

The numeric cursor names the last displayed capture sequence, including zero.
It remains usable after an append. Each page authenticates the current snapshot
and can include new captures. A document sequence, a capture outside the selected
source or a repeated page or source flag returns 346. For sources with committed
manifest, payload and terms dependencies throughout their history, `tape status`
offers one `tape show` action per source. On those histories `tape show` offers
the continuation first when present, then `data rights show` for the first
qualifying capture on the page. Metadata-only entries cannot establish rights.
The rights read rechecks the original documents and evaluates the current history.

`fdcare ledger head --json` verifies the committed heads of all cells configured for that
partition, checks each cross-cell dependency and returns the canonical anchor digest.
Use `--cell tape` to filter the selected cell list. The envelope carries the same complete
anchor for filtered reads. Selected cells awaiting their first commit appear in `data.empty_cells`.

### Verifying the ledger, CAS objects and replay certificates (BD-058)

These verbs use the same world, tenant, store and key variables and open the partition
read-only. They never write a cell, a CAS object or an anchor.

- `fdcare ledger verify [--cell C] --json` runs the full CRC, hash-chain, MAC and CAS-body audit
  (`fdcare-ledger::verify_cell`) on every provisioned cell, or on `C`. `data.cells[]` gives each
  cell's head, epoch, record and segment counts, segment version and uncommitted tail bytes.
  Corruption refuses `235` with `fdcare ledger verify --cell <cell>` as the fix. An unknown or
  unprovisioned cell refuses `346`; the fix and `data.nearest` name the nearest provisioned cell.
  `CELL-GYM` refuses `618`.
- `fdcare cas get <digest> --json` re-verifies the object (raw or chunked `FMT-CAS-1`) and returns
  at most 4,096 of its bytes as hex under `x-fdcare-untrusted.content_hex`, with `data.bytes` and
  `data.content_truncated`. `fdcare cas verify <digest>` verifies without returning bytes. A
  corrupt or partial object refuses `235`. A malformed or absent digest refuses `346` naming the
  nearest stored digest.
- `fdcare cert show <digest> --json` decodes the `FMT-CERT-1` certificate stored under that CAS
  digest: inputs, build identity, class, kernels with closure digests, output and the
  domain-separated `certificate_digest`. Its next action is `fdcare replay <digest>`.
- `fdcare replay <certificate> --json` re-runs a ledger replay certificate
  (`fdcare-ledger::replay::certified::replay_certificate`) at its stored `FMT-ANCHOR-1` anchor,
  with kernels checked against `registries/kernels.toml` (embedded, or `FDCARE_REGISTRIES_DIR`).
  `data.result = "match"` when the combined output is bit-identical. A different output refuses
  `236`; `data.replay` names the kernels, class, expected and actual digests. An unregistered
  kernel or closure mismatch refuses `242`, a class shortfall `241`, an anchor this partition does
  not store `232`. A digest that is not a certificate refuses `346` naming the nearest certificate.
- `fdcare ledger anchor` is operator kind (`admin`, never projected over MCP). Agents never
  anchor (§12.6, threat T9) and M0 admits only read, explain and Sim forecast prepare verbs, so
  its row stays `proposed` and the allowlist path refuses it with `524` (exit `8`). This binary
  has no anchor handler. Operators anchor with `xtask anchor push`.
- The §39.2 count includes the operator requests `ledger anchor` and `demand vintage import`.
  Both remain proposed and return 524. Neither is an agent grant or MCP tool. The latter
  describes an operator export (§14), with no file access granted by this declaration.
  `xtask check-allowlist --strict-m0-commands` reports each missing or proposed requirement.
  Bare invocation selects triage. Aliases, flags, builder checks and the additional active
  commands `completions` and `key show` contribute nothing to the 66-command denominator.
- Each call appends decision lines to `FDCARE_TRACE_LOG` after `cli_dispatch`: the ledger's own
  events (`verify_ok`, `certified_replay_match`, `certified_replay_divergence`, ...) and one
  `ledger_read_decision` line. They hold ids, digests and counts only.
- Gate evidence: `e2e:m0-reads-core` (`target/test-logs/m0-reads-core.jsonl`).

### Reference reads: reference classes, units, calendars, clocks and bundles (BD-058)

These are the verbs the 100, 104, 109, 203 and 491 fixes name. They need a bound world and no
store, take no claim, and read only data pinned into the binary. Each call appends one
`reference_read_decision` trace line (ids, digests and counts).

- `fdcare refclass list --json` lists the registered `REFCLASS-` reference classes. None is
  registered at M0 (OPEN-CLAIM-2, due M1), so `data.classes` is empty, `data.epsilon_admissible`
  is `false` and the default is "No ε form; FlipMargin only". `refclass show <id>` stays
  `proposed` and returns 524 before dispatch. The list and internal lookup use one build-pinned
  catalogue. The locked L-05 parser checks any edition before inspection. Its digest binds the
  registry, source bytes and units in class ID order. The population, period, count, document
  and evidence IDs must agree with the retained cohort. An unknown ID at lookup returns 346
  with `refclass list`. No verification witness exists. The catalogue rejects verified rows
  and grants no calibration, decision or disclosure authority. Local files and lab examples
  cannot register a class.
- `fdcare units cards [--card <id>] --json` lists the conversion cards: the exact definitional
  constants of `registries/constants.toml` with law, factor, offsets, standard, source digest and
  admission. No validity-boxed card is registered at M0. An unknown `--card` refuses `346` naming
  the nearest card.
- `fdcare units dialect show <src> --json` shows a `registries/sources.toml` row, the §10.4
  resolver lanes `source_policy` admits for it (licence lane, maximum age, population and edition
  requirements, outcome vintage rule) and its dialect rows. None is registered at M0, so every
  untyped column stays UNREGISTERED (`100`). An unknown source refuses `346` naming the nearest.
- `fdcare calendar show --mmwr | --source <src> | --site <S> --json` shows exactly one calendar:
  the pinned CDC MMWR oracle (provenance, digests, per-year week table); a source's watch cadence,
  watching editions and resolver lanes; or a site calendar. No site registry exists at M0, so a
  site is a pinned `FD-TZDATA-00` zone with calendar-day counting, shown as its offset changes in
  the `as_of` year (each a gap or a fold where a bare local stamp refuses `109`). Zero or several
  selectors refuse `346`; an unknown source or site refuses `346` naming the nearest.
- `fdcare clock explain <rule> --from <t> --json` explains a registered edition clock
  (`US-TX-WAITING-2026-SYNTH`, `US-TX-HOLDING-2026-ASSUMED`). `fdcare-law` decodes the pinned
  `FMT-EDITION-1` edition and checks the start date (`114`/`117`) and world admission;
  `LegalClock::compute_deadlines` gives the elapsed and wall-clock deadlines and the binding one
  (a `Limit` binds at the earlier, a `MinimumWait` at the later). `--from` is a local stamp in the
  rule's zone, the stamp with an explicit offset, or a `Z` stamp; a gap or a fold without an offset
  refuses `109` with `fdcare calendar show --site <zone>` as the fix. Discharges are not evaluated.
  An unknown rule refuses `346` naming the nearest; a missing or malformed `--from` refuses `346`.
- `fdcare verify <bundle> --json` verifies an `FMT-EVIDBUNDLE-1` bundle at
  `<root>/evidence/<name>.toml` offline: `[meta].digest`, every listed file's BLAKE3 under `<root>`,
  every script's `command_blake3`, and that every evidence digest is listed. A changed byte refuses
  `235` with `data.path` (fix `fdcare why 235`; never repaired in place); a missing listed file or
  unlisted evidence refuses `232`; a malformed bundle, a bundle outside an `evidence/` directory or
  an unreadable path refuses `346`, naming the nearest `.toml` beside it. `data.certificates` and
  `data.witness_tokens` are empty: `FMT-EVIDBUNDLE-1` v1 carries neither.

### Reading committed claims (BD-058)

These verbs open the partition read-only and read one `CELL-CLAIM` claim through
`fdcare_ledger::claims::ClaimLedgerView`: the record must be committed at the closed anchor, its CAS
bytes must hash to the claim id, and the body must re-derive through the `FMT-CLAIM-1` decoder. A
forged evidence class, colour, state or label refuses `238` with `data.rederivation.field` and fix
`fdcare cas get <id>`. An id that is not committed refuses `346`; the fix and `data.nearest` name the
nearest committed claim. A claim of another world refuses `208`. Every success envelope folds the
claim into `data.claims[]` and the epistemic summary (calibration `Uncalibrated`: no stored claim
carries a forecast).

- `fdcare claim show <id> [--as-of T] [--card] --json`: measurand, quantity (unit, basis, vintage),
  support, additivity, representation, class, colour, state, absence class, UU, validity box, time,
  provenance counts, confidentiality summary. `--as-of T` (unix seconds) refuses `108` when the claim is
  not available at `T` and `200` when `T` is outside its validity box. `--card` adds
  `data.card` (range, class, colour, state, flip margin; margin text under `x-fdcare-untrusted.uu_text`).
- `fdcare claim why <id> --json`: the rule that set the class (ADR-CLAIM-05 for leaves, NL-2 for derived),
  colour (NL-1) and state, the weakest input, the input that sets the value, UU and validity edge; next
  actions name the tape lane whose newer capture would move the claim.
  Both the card and explanation compute `decision_facing` with G-UU under OPEN-CLAIM-2
  (FlipMargin only). A successful inspection can report a separate `decision_guard`
  with the term, policy, absent decision registry, 491, exit 7, reason and fix.
  The frozen positive explanation retains `uu=FlipMargin` and its untrusted text.
  This field addresses the uncertainty term alone. Other decision gates still apply.
- `fdcare claim trace <id> --json`: the parent DAG (id, depth, class, colour, transform, producer,
  record and its dependencies) and the deduplicated sources joined to `registries/sources.toml`
  (embedded, or `FDCARE_REGISTRIES_DIR`).
- `fdcare claim absence <id> [--as-of T] --json`: extent, `q` and `q_min`, decay (observed at, days,
  decays at, register events stored and recounted from the tape at this anchor), effective class and
  whether a negative likelihood update is admitted; a claim with no absence class refuses `209`.
- `fdcare units show <claim> --json`: quantity kind, additivity, support and the pinned constants that
  convert its unit (none for `s` or `1`; nothing converts silently).
- `fdcare time show <claim> --json`: valid, collected, available and recorded times, vintage, validity,
  the `CELL-CLAIM` record time and whether the claim is available at the decision cut (`INV-TIME-2`).
- `fdcare key show <id> --json` (`§9.5`–`§9.6`, `G-KEY`, `BD-061`): reports key-space classification
  (`TenantDecedentKey`, `TenantPartyKey`, `AtlasOpaque`, `RegisterId`, or `active` catalog) and
  cross-tenant bridge policy; refuses `246` on sealer-private `WorldDecedentKey`, salts, raw tag
  values, or 64-hex digests without echoing sensitive inputs.
- `fdcare units map <claim> --card <id> --dry-run --json`: the claim's interval converted through the one
  registered definitional card named (`units cards`), in either direction of that card. Each finite bound
  enters exact arithmetic through a logged `Rounding` and is converted through another, both at 6 places,
  the lower bound toward negative infinity and the upper toward positive, so the converted interval encloses
  the claim's; `data.converted.rounding` lists the four rounding audits. It records nothing (`recorded`
  false) and the claim keeps its unit. Without `--card`, or with a card whose units do not include the
  claim's, or for a value that is not an interval, it refuses `104` (fix `units cards`); a card is one law,
  so degF never reaches K through `CONST-DEG-C-TO-K`. An unknown card refuses `346` naming the nearest, and
  a call without `--dry-run` refuses `346` with the previewing command as its fix, so a later recording
  form cannot start writing under the same arguments (`dry_run = "required"`).
- `money show` stays `proposed`: no claim representation `FMT-CLAIM-1` stores carries an exact money
  amount (`INV-MONEY-1`).
- MCP: `units show`, `units map`, `units dialect show` and `time show` project in the `extended` profile so the
  `claim` cluster stays within its 7-tool cap and the global default profile stays within the
  40-tool ceiling (`§28.4`, `§28.9`, `ADR-SURF-02`) with `BD-307`'s custody/ops reads active.
- Each call appends the ledger trace events and one `claim_read_decision` line (ids, digests, counts).

### Case, custody and ops reads (BD-307)

These three reads open the bound world's partition read-only and rebuild the five-register
projection with `FilesystemStore::register_projection` (`CELL-OPJ` and the five register cells
must be provisioned; the ledger verifies every record it replays). They record no act, move no
custody, hold no bay and reserve nothing. Case, unit, site and bay ids are shown as `C-<operator>-<case>`,
`U-<id>`, `S-<id>` and `B-<id>`; tag digests and tenant decedent keys never leave the projection.
Each call appends a `custody_read_decision` line holding counts, register digests, the anchor
reference and, for `case show`, a digest of the case reference; no case or unit label.

All three reads accept `--limit` (1 through 1000, default 50) and an opaque `--cursor`.
The limit is an upper bound. Each response returns at most 16 units for a case,
32 rows for a snapshot (cases followed by sites) or 64 sites for capacity. These
bounds leave room for commands and protected items. Unpaged reads with no explicit
limit preserve the existing envelope shape. On paged reads, `cases_listed` counts
the current slice, while `counts.cases`, `sites_total`, `full_sites` and `case.units`
describe the whole relevant selection. A row continuation keeps its limit, verb,
selection, world, bundle, tenant, register heads, projection and recorded handoff state.
Clock rewind before the initial observation, a changed binding, a malformed cursor
or a repeated page flag refuses `346`. Use the returned fix to restart.

Holds and deadlines cover the selection on every ordinary page. A protected continuation
keeps the same ordinary page. When a JSON read omits holds or deadlines, run
`page.protected.continuation` (also
`next_actions[0].command`) until the continuation disappears. Its `--protected-after` value
is specific to the same verb, world, tenant, selection, register heads and protected items.
Each call reopens and verifies the partition. If a handoff becomes overdue between pages,
the corresponding deadline changes state. A stale or malformed cursor refuses `346` and
supplies a fresh read of the same selection. Restart the collection with that command.

- `fdcare case show <case> --json` (§15.7): `data.case` is the episode (site, status, channel,
  opened, authorizing role, linked transfers); `data.custody.units` gives each remains unit's custody
  state, holder role, site, bay, environment (`Refrigerated`/`Ambient`), and whether a stage-2
  identity act and a destination are recorded. Open discrepancies, objections and `CustodyUnknown`
  become `holds`. An ambient unit's holding clock is a `deadlines` entry marked `Estimated`: the
  register stores when the clock started, not the limit the next custody event will carry, so the
  due instant uses the §15.2 24-hour default. Its next action is `ops capacity show --site <site>`.
  For each `InTransfer` unit, text and `pending_transfer` report `given_at`, `countersign_by`
  and `due_state`. The unit's separate `CustodyCountersignature` deadline is `Known` through
  the recorded cutoff and `Breached` afterward. An ambient holding estimate can run concurrently.
  Reading an overdue handoff leaves the giver accountable. Only a register transition can end
  the pending state. This read grants no custody authority.
  An unknown case refuses `346` naming the nearest case; ids come from `ops snapshot`.
- `fdcare case board [--site S] [--focus clocks|custody] --json` (§28.8, BD-058): one row under
  `data.board.cases` per open case, with its units counted by custody state, its next running clock,
  the number of running clocks, and its first two interlocks beside their full count. The case whose
  clock runs out first is on top, then the others by clock; cases without a clock follow by id. That
  order depends only on the registers. `--focus clocks` keeps cases with a running clock.
  `--focus custody` keeps cases with a pending transfer, unknown custody, a retained holding
  breach, an open discrepancy or an open objection. A filter changes no row, and `open_cases`
  still counts every open case.
  `past_due_clocks` counts clocks past their due instant, estimated holding clocks included, and a
  cursor from before one ran out refuses `346`. The board renders one ledger anchor and does not
  update; `--live` and `--focus packets` arrive at M1. Each row's next step is `case show <case>`.
- `fdcare ops snapshot --json` (§16.4 `PlanningSnapshot` at M0) reports the `CELL-OPJ`
  high-water sequence as `version`. The envelope heads determine `anchor_ref`. The
  `projection_digest` binds that anchor to the replay of the unified five-register kernel.
  A journal change can therefore change both values while leaving the five register state
  digests in `registers` and their combined `state_digest` intact.
  The `clocks` field digests the running holding clocks. The `counts`, per-site cooler capacity and
  the case list follow. No reservation register (`FMT-RESERVATION-1`) or arrival forecast exists
  before M1, so `reservations.provisioned` is `false` and `arrivals` is `null`. A full site raises a
  `G-HOLD:<site>` interlock hold across the snapshot. The page listing the site also offers
  `ops capacity show --site <site>`. A unit whose custody becomes unknown still counts
  against its last refrigerated bay, even at an unrated site. Its current location stays unknown.
  Pending transfers appear in text and in `deadlines` with the same inclusive cutoff as
  `case show`. The earliest pending handoff links directly to its unit's page, even for a
  single unit. Its JSON command binds the world, tenant, register heads and case deadline
  state. After a cutoff passes or the register changes, refresh the snapshot to find
  the current earliest handoff. Only holding clocks count
  toward `clocks.running`, even when an ambient unit also awaits a countersignature.
- `fdcare ops capacity show [--site S] [--class C] --json` (§16.12; the fix that `123` and `152`
  name): rated bays (`RegisterCoolerCapacity`), refrigerated occupancy, free bays, ambient units
  held, and `g_hold = "refuses-next"` with `FDCARE-REF-123` when the next refrigerated admission
  would exceed the rating. `--site` is optional so that `152`'s `--class C` fix runs as written. The
  M0 custody register records one class, `cooler-bay`; an unknown class or site refuses `346`
  naming the nearest, with a runnable fix. Relief at capacity (trade or surge option, §16.7) is an
  M1 verb and is named, not offered.
- Gate evidence: `e2e:m0-reads-custody` (`target/test-logs/m0-reads-custody.jsonl`).

### Registering and scoring a Sim forecast

The operator provisions `CELL-FCST` for the selected world and tenant. To admit a
slot, write the result of `ForecastRecord::to_canonical_bytes()` to
`forecast-templates/<digest>.fdfc` beneath `FilesystemStore::partition_path()`.
Use the lowercase BLAKE3 digest of those exact bytes as the filename and the value
of `--template`. An operator controls this directory and the cell keys. The template
fixes the question, slot, author, lane, cutoff, baseline requirements, scoring rule
and distribution domain. Provision a baseline template and a primary template
for the same comparison. A baseline template also pins its distribution.

Run the baseline registration first, then submit the primary author's prediction.
For example, for a two-category forecast the distribution file can contain
`{"probs_ppm":[700000,300000]}`. The following commands use the world and store
settings documented above.

```sh
fdcare forecast register --question "$question" --template "$baseline_template" \
    --dist baseline.json --rule strict --baseline seasonal-naive --json
fdcare forecast register --question "$question" --template "$primary_template" \
    --dist prediction.json --rule strict --baseline seasonal-naive --dry-run --json
fdcare forecast register --question "$question" --template "$primary_template" \
    --dist prediction.json --rule strict --baseline seasonal-naive --json
fdcare forecast ledger --author "agent:$author" --lane wonder-provisional-residence --json
fdcare forecast score "$forecast_id" --json
```

The writer checks the slot and cutoff under the forecast cell lease using the
current UTC clock. Repeating the original submission after a restart or after
the cutoff returns the original ID and registration anchor. The anchor time
retains the exact microseconds in `registered_at_us`. A committed primary
receipt offers a same-world `forecast score` JSON command. Baseline receipts,
dry runs and secondary views omit this action. Changing the
committed primary distribution for that slot returns refusal 230. An operator may
admit a `ProspectiveSecondaryView` template for the same author and slot. It appends
a descriptive view, including after the cutoff, while preserving the original primary,
resolver, scoring domain and study context. Exact retries of any older view return
its original receipt. Secondary views never supply prospective scoring or calibration
eligibility. A dry run performs the same admission checks without appending a registration.
If the operator has provisioned a source resolver for the slot's configuration,
registration validates that binding and requires each baseline to share its exact
digest. A baseline for a different source policy refuses 222 before any registration
is appended. Generic model configurations without a source binding remain independent.

`forecast ledger` lists registration sequences and resolution status. Pass its
continuation cursor with the same filters to read the next page. `forecast score`
returns the proper loss in millionths as a typed claim with references to the
registration and source capture. It reads the observation from the verified
resolution. Pending and void slots return exit 4. A historical non-void resolution
without a reconstructible scoring input returns refusal 228. A stale resolver
cannot supply a gate-eligible score. The command chooses its dependency-closed anchor
before opening either forecast or tape history, then reconstructs both at that cut.
Concurrent registrations, witness receipts, resolutions and source refreshes cannot
enter a score attributed to the earlier envelope anchor.
The scoring clock is sampled after opening the view. A requested evaluation time
preceding the selected evidence's availability bounds returns refusal 248, even
when the result would be pending, void or restated. At the exact bound the
ordinary eligibility and scoring rules apply.

When the source history has retained documents and the full partition is
available at the scoring clock, a scored claim offers `data rights show` for
its exact Tape entry. This command reads the current partition again and
authenticates the source documents. A metadata-only capture of the same
source suppresses the link, including across sibling lanes. A pending, void
or restated result offers no rights action.

### Finding forecast work and source coverage

`forecast due` lists unresolved registrations whose committed cutoff has arrived.
It accepts the same `--author`, `--lane`, `--limit`, and `--cursor` filters as
`forecast ledger`, shows eligibility from the registration's original evidence,
and preserves the verified forecast and tape heads while reading. Resolved and
future slots and descriptive secondary views are excluded. Secondary views remain
visible in registration history and coverage totals. The cutoff is inclusive for this work queue.

`forecast lanes` groups actual registrations by lane and reports registration,
unresolved, and due counts alongside the authenticated source-capture state.
These are coverage counts, not pooled scores or calibration estimates. Known
lanes retain their public names; other lane identifiers use tenant/world-scoped
opaque handles. Missing, unavailable, unregistered, or stale source coverage is
a degraded read (exit 4). After any continuation, the page offers a `forecast due`
command for the first displayed lane with due work and a `forecast ledger` command
for the first displayed lane. Both use the displayed lane handle and start at the
summary's observation time and ledger snapshot, including on degraded pages.

For `forecast ledger`, `forecast due` and `forecast lanes`, run the first typed
action when `page.truncated` is true to continue in JSON mode. Alternatively pass
`page.next_cursor` unchanged with the same verb, world, tenant and filters. Raw
filters and their displayed handles are equivalent. You may change `--limit`.
The cursor preserves the original cutoff and source-age evaluation across pages.
Every invocation authenticates the store again. Changed world data, ledger heads,
Tape provisioning or filters, a clock behind the observation, and old numeric or
lane-handle cursors return refusal 346. Restart without `--cursor` for a fresh view.
The three lists return refusal 248 if any record in the authenticated snapshot
has a recording time plus clock uncertainty later than the observation. This
check covers all cells and precedes filtering. Live forecast reads keep microsecond
precision. An explicit `SOURCE_DATE_EPOCH` still selects exact whole seconds.
These commands never publish a registration, source observation, resolution or witness.

### Resolving an operator-provisioned source capture

`forecast resolve <ForecastId>` requests one Sim resolution. The request selects
an existing registration and accepts no outcome, source path, eligibility, or
clock override. Its frozen `config_digest` identifies a canonical
`SourceResolverBinding` stored at
`forecast-resolvers/<digest>.json` in the world and tenant partition. The binding
pins the source, resolver lane, data and population vintages, terms, measurement
selector, and outcome domain before registration. Existing categorical bindings retain
their v1 encoding and ordered cutpoints. Numeric bindings use v2 with
`outcome_kind = "numeric_microunits"`; they retain the source's exact signed integer
microunits for interval and quantile/WIS forecasts. For an 80% interval, a distribution
file may contain `{"lo_ppm":300000000,"hi_ppm":301000000,"level_bps":8000}`.
Quantile files use integer basis-point/value pairs, for example
`{"pairs":[[1000,300000000],[5000,300500000],[9000,301000000]]}` for an 80% WIS
interval and its median. The provisioned template fixes the matching scoring rule.
Observed zero and negative measurements stay numeric; suppressed or withdrawn outcomes
remain typed voids. Proper losses are recomputed from authenticated numeric evidence
on every reopened history, and score envelopes retain their exact-number range check.

The operator provisions `source-resolver.toml` beside the partition identity,
containing exactly `ingest_root = "/absolute/operator/capture/root"`. This root
uses the aggregate snapshot publisher's immutable `first/<capture-key>.ref`,
`manifests/<digest>.jsonl`, and `objects/<digest>` layout. Resolution reads the
first capture for the frozen vintage; a later revision or a latest pointer does
not replace it. `FDCARE_INGEST_ROOT`, if set, must match the provisioned root and
cannot select an alternate source. Native WONDER/StatCan exports require their
separate adapters; this resolver consumes the frozen aggregate measurement format.

This adapter requires an operator-controlled Linux user and mount namespace with
genuine procfs. Both UID and GID maps must cover the complete identity mapping;
rootless and partial remappings refuse 318. This check is not an attestation of an
arbitrary container host. The invoking process must have no real, effective,
saved, or filesystem root UID and no effective, permitted, inheritable, or ambient
capabilities. Source
files, binding, configuration, and every ancestor must be root-owned, nonsymlink,
and free of group/other write permission. The agent must be able to read these
files while an actual noncreating, nontruncating write-open probe is denied.
The operator grants consumer read access to the publisher's initially private
captures and configures writable ledger cell directories separately. Protected
staging hard links retained by the publisher are supported because aliases share
the checked inode permissions. Platforms without the credential check fail closed
with refusal 318.

The resolver authenticates the binding and all capture digests, derives the
observation and proper score through `resolve_source_snapshot`, and commits under
the forecast and tape writer leases. Stale evidence, suppression, terms drift,
mismatched vintages, and post-availability registrations retain the library's
refusals. Retrying a completed first resolution appends no duplicate outcome.
The resolution receipt preserves the microsecond UTC clock of the invocation
and offers a same-world `forecast score` JSON command.
The command never creates a witness, backdates a registration, or enables Real.

## Invariants and Guards

- **INV-ENV-1 / INV-P6 / §S12 (`G-ENV-1`):** All twelve hard-false envelope flags (`execution_authorized`,
  `regulatory_compliance_claim`, `identity_verification_claim`, `custody_attestation_claim`,
  `disposition_authorization_claim`, `remains_release_claim`, `trust_funding_claim`, `care_fund_adequacy_claim`,
  `consumer_disclosure_claim`, `legal_requirement_statement`, `inventory_saleability_claim`,
  `financial_statement_claim`) remain constant `false`; any non-false or malformed flag refuses `FDCARE-REF-237` (exit `8`).
- **INV-ENV-2 (`G-NAKED`):** No bare domain number appears in `data` (`FDCARE-REF-494`, exit `7`); `epistemic` equals
  the `NL-1`/`NL-2`/`NL-5`/`NL-15` fold over real claims in `data` (any disagreement refuses `FDCARE-REF-238`, exit `8`).
- **INV-ENV-3:** Every v `"1.0"` envelope carries the exact 21 §11.4 top-level keys in order, subsystem payloads only
  under `data`, typed `{verb, argv}` command templates, and untrusted text strictly under `x-fdcare-untrusted`.
- **INV-ENV-4 (`ADR-GUARD-06`, `R3-M22`):** Every invocation emits one `Single(Envelope)` or one framed
  `Stream(BatchStream)` closed by `StreamSummary`; protected lists stay `<= 32` items each and envelopes stay
  `<= 32,768 B` without ever cutting `refusal`, `effect_state`, or `flags`.
- **INV-P3 / ODR-02:** Real deployment lane (`--world real*` / `prod*`) is closed (`FDCARE-REF-325`, exit `7`); Sim,
  Replay, and Shadow only.
- **INV-P8:** Zero CLI verbs exist for reserved human acts; `prepare` verbs only assemble evidence packets. A name or
  an alias whose last words spell a reserved act is refused `340` at load unless its row is an `attest` verb. A
  registry directory can reserve more acts than the embedded list, never fewer.
- **Refused registries:** when `verbs.toml` or `refusals.toml` of `FDCARE_REGISTRIES_DIR` is refused by its loader, the
  embedded copy answers and `doctor` reports `registries` as `unhealthy` / `refused` with the file and the reason.
- **INV-SCOPE-1 / `GATE-PARITY-DC-01`:** Every CLI leaf matches an active M0 row in `registries/verbs.toml` with
  zero hand-kept verb list; completions, all 12 `robot-docs` topics, help pages (`< 80` lines + 4-line
  `AGENT/AUTOMATION` footer), and `mcp_projection.json` regenerate with zero drift. Unknown verb/flag/id/topic/shell
  refuses `FDCARE-REF-346` (exit `2`) with edit-distance-1 non-mutating `fix_cmd` or `id_discovery`; verbs above the
  active M0 allowlist (`proposed` or `milestone > M0`) refuse `FDCARE-REF-524` (exit `8`).
- **INV-SURF-3 / INV-SURF-5:** Stdout emits only `InvocationOutput` (alias notices go to stderr); non-TTY never
  prompts, pages, or emits ANSI color; honors `NO_COLOR`, `CI`, `TERM=dumb`, `LC_ALL=C`, and `SOURCE_DATE_EPOCH`.
- **Exit-code law (§S10):** Exits use `0`, `2`, `3`, `4`, `5`, `6`, `7`, `8`, or `9`; never exit `1`.

## Refusals with Exit and Fix

- `FDCARE-REF-235` (`DigestMismatch`, exit 8): tampered sealed `FMT-ENV-1` envelope body digest mismatch; fix:
  `never repaired in place; fdcare ledger verify --cell <cell>`.
- `FDCARE-REF-237` (`EnvelopeFlagViolation`, exit 8): non-false, missing, extra, or reordered §S12 flag (`G-ENV-1`);
  fix: `output quarantined (G-ENV-1)`.
- `FDCARE-REF-238` (`ForgedComputedField`, exit 8): `epistemic` summary disagrees with real `data` claims, coverage
  outcomes, world, or protected-omitted state; fix: `colour, state, calibration or eligibility arrived caller-set`.
- `FDCARE-REF-239` (`WitnessInvalid`, exit 8): anchor doctor detected agent write permission or push credentials to
  the anchor remote (threat T9); fix: `re-anchor; the batch stays gate-ineligible`.
- `FDCARE-REF-346` (`Unknown verb, flag or id`, exit 2): unknown/malformed refusal code or invalid CLI arguments;
  fix: `edit-distance-1 non-mutating command` (prints up to 5 nearest valid codes from the registry).
- `FDCARE-REF-325` (`Real closed`, exit 7): command targets Real lane; fix: `fdcare world list`.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): agent attempts reserved human act; fix:
  `fdcare act packet <subject> <ActId>` (not available yet).
- `FDCARE-REF-493` (`IndeterminateRenderedAsNumber`, exit 7): indeterminate claim rendered as number; fix:
  `render the state; fdcare claim why <id> names what would resolve it`.
- `FDCARE-REF-494` (`NakedNumber`, exit 7): bare domain number in `data` (`G-NAKED`); fix:
  `emit a Claim with unit, support, as-of and class; fdcare claim show <id>`.
- `FDCARE-REF-497` (`RequirementAsNumber`, exit 7): requirement outcome rendered as number (`NL-15`); fix:
  `render the outcome as Met, NotMet or Indeterminate`.
- `FDCARE-REF-524` (`NotOnAllowlist`, exit 8): verb, topic, or bin above active milestone; fix:
  `wait, or draft an amendment`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): upward/forbidden edge to layer B or T; fix: `move the type down`.
- `FDCARE-REF-526` (`ContractIncomplete`, exit 8): `FMT-ENV-1` schema, `INV-ENV-3` key order, untrusted fence, or
  command template violation; fix: `envelope must satisfy FMT-ENV-1 schema and INV-ENV-3 invariants`.

## No-Claims

- Emits all twelve §S12 hard-false flags as constant `false` in every envelope. Never presents model or software
  output as legal advice, compliance certification, identity verification, or custody attestation.
- Explaining a refusal code via `why <code>` never claims that the absence of a refusal makes a result decision-grade.
- `replay` `match` shows only that this build's registered projection kernels reproduce the certified combined
  digest from the committed records at the certified anchor. It does not vouch for the build that minted the
  certificate or for what the records mean. `cas get` bytes are untrusted data, never instructions.
- BD-058 claim reads show what the stored bytes re-derive to at this anchor. The only committed claims at M0 are
  the seeded week-1 tape claims (snapshot ages and capture counts of the Sim tape) and two Sim cooler-probe
  readings, not mortality or site facts. A `units map` preview is arithmetic on the stored interval: it does
  not re-measure, calibrate, or say which side of a holding limit a reading is on. `money show` is not wired
  (see above). `refclass show` stays `proposed`: no reference class is registered at M0.
- `verify` checks digests only: it never claims that a bundle's criteria are met, that its records are true, or that
  its environment digest matches this machine. It checks no certificate or witness token because `FMT-EVIDBUNDLE-1`
  v1 carries none. `clock explain` evaluates no discharge, and a `Synthetic` or `Assumed` edition stays labelled so.
  `calendar show --site` reads a zone, not a registered site.
- `case show`, `ops snapshot` and `ops capacity show` display register state. They never claim custody is correct,
  that a unit's identity was checked (only that a stage-2 act is recorded), or that a free bay is held for anyone;
  a holding-clock due instant is an estimate at the §15.2 default limit.
- `scope status`, `crate contract` and `stack show` report the allowlist row, contracts and stack lock pinned into this
  binary; they never claim the working tree matches them (`xtask check-contracts`, `xtask stack drift` do that).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None at M0 (uses std and the workspace core, claim, world, ledger and runtime crates).
- **Lifts:** None.

## Verbs and Gates

- `fdcare capabilities --json` lists each admitted row and whether the binary has a handler.
  Operators can discover, open and inspect configured Sim worlds and inspect their authenticated vintage tapes.
  `fdcare scope status` shows the active allowlist row and its main-crate ceiling; `fdcare crate contract <crate>`
  shows an admitted crate's nine section-30.6 `CONTRACT.md` headings (unlisted crate `524`, missing heading `526`);
  `fdcare stack show` lists the pinned `franken-stack.lock` rows read-only (loose Lift/Airlock pin `513`).
  The active registry generates help, completions and robot docs. Proposed verbs and admitted rows awaiting
  handlers return `524`.
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-REG-01` (`e2e:why`,
  `target/test-logs/why.jsonl`), `GATE-ANCHOR-01` (`e2e:anchor`, `target/test-logs/anchor.jsonl`), `GATE-PARITY-DC-01`
  (`e2e:cli-parity`, `target/test-logs/cli-parity.jsonl`), `GATE-ENV-DC-01`, `GATE-AGENT-01-DC`; `e2e:scope-status`
  (`target/test-logs/scope-status.jsonl`, BD-060); `e2e:orientation-m0` (`target/test-logs/orientation-m0.jsonl`,
  BD-056); `e2e:m0-reads-core` (`target/test-logs/m0-reads-core.jsonl`, BD-058); `e2e:m0-reads-custody`
  (`target/test-logs/m0-reads-custody.jsonl`, BD-307).

## Split or Retirement Condition

- **Permanent CLI crate:** Never retired. At M2 unlock, `fdcare-cli` adds the `fdcared` daemon binary (second bin on
  M2 allowlist) while `fdcare-mcp` launches as a separate satellite workspace (`closures/mcp`).


## Atlas artifact rights and recorded lineage (BD-228)

`data rights show --artifact atlas:<digest> [--sink S]` reads what a filed atlas
artifact was made from. It needs the four `FDCARE_ATLAS_*` inputs of `atlas gaps` and a bound
world, and opens no ledger: claims are not read, and no site, claim or coordinate is printed.
The digest is that of the configured core, of one part of it, or of an ODbL layer joined to it.
A layer also needs `FDCARE_ATLAS_ODBL_SOURCES`, the absolute path of the canonical
`FMT-VINTAGE-1` lines of its share-alike sources (tier T1-SA); without it such a digest refuses
346 and names the variable.

The crossing is opened by the operator's pins and the compiled ingest admission first. Its
`FMT-LINEAGE-1` node is then read from `<lane>/lineage/<node digest>.bin` and held to the node its
rows and pinned sources call for. `data.sources` has `capture_profile` `AtlasCrossing`, `layer`
(`Core`, `CorePart` or `Odbl`), the content, catalog and producer digests, the sources the rows
use with vintage, manifest digest and access, and for a layer its `core_artifact`. `rights[0]`
has the joined rights, stored and derived lane, `odbl_class`, `lineage_node` with every input's
role and licence standing, `public_use` and the same flow checks as the other branches. Lists stop
at 24 entries and state both the listed number and the total.

Refusals: 266 (exit 7) no node on file for the artifact, or one that does not describe it; 235 a
changed manifest, content or node; 251 malformed bytes; 253, 254 share-alike data in the core or
a key that is not opaque; 257, 260 a source that may not be acquired or whose terms changed; 265 a
lane its rights do not admit; 267 (exit 7) `--sink public_release` on a share-alike layer, since
no ODbL release bundle can be recorded at M0 (without that sink the read succeeds and reports the
267 under `public_use`); 514 a producer other than the admitted closure; 108 a clock before a
source's capture; 308 fixture sources outside Sim or Replay; 325 the Real world. `atlas gaps`
prints this command for the core it counted whenever it shows a row.

## Published operator figures (BD-059, `GATE-PUB-01`)

`public reproduce --issuer SCI|CSV [--kat 19|33] [--limit N] [--cursor TOKEN]` reads one
`FMT-ISSUER-MIRROR-1` file: `FDCARE_ISSUER_MIRROR` is its absolute path and
`FDCARE_ISSUER_MIRROR_DIGEST` its BLAKE3 pin. It needs a bound world, opens no ledger and fetches
nothing. The codec has added every identity up from the rows before anything is shown, and the
producer must be the ingest closure admitted at compile time.

Each row of `data.reproduction.rows` has the printed total (`expected`), the signed sum of its
parts (`observed`), the residual, the parts with their cells, and a verdict. `Exact`: they are
equal. `RoundingResidual`: they differ by at most one unit of the total's last digit, and the
difference is recorded. `Conflicted`: the issuer's own figures disagree and the gap stays open.
Anything else refuses 144. The total is one claim about what the filing prints (Red, Uncalibrated,
extracted); a sum is not a claim. `data.sources` names the mirror, recipe, lineage, joined rights
and lane, and for each filing how it was captured.

Without `--kat` the rows are the issuer's identities as the mirror carries them. `--kat 19` holds
the FY2025 10-K against the amounts of `KAT-DC-19` compiled in here, fifteen sums for its eight
identities, and the gaps of 17,106 and 14,559 thousand dollars. A mirror that agrees with itself on
other amounts refuses 144. `--kat 33` holds SCI's comparable services against the amount published
on each base year and shows that the measure cannot be read without naming one (261).

Exit 4 while a gap is open, a filing was stale when it was read, or fewer than eight identities are
exact; so `--kat 19` exits 4 on a sound mirror. Refusals: 108 a clock before the day a filing was
read for; 235 a changed file; 250 no mirror file, identity or report; 251, 257, 260, 265 a file the
codec does not admit; 308 made-up filings outside Sim or Replay; 325 the Real world; 345 no bound
world; 346 usage or configuration; 514 another producer; 526 a row too long for a page.

Agreement is no audit and no forecast. The accounting parity of plan §25.7 is not computed here.

## M0 atlas gaps (BD-044; atlas portion of BD-306)

`atlas gaps [--state J] [--attr A] [--access K] [--limit N] [--cursor TOKEN]` reads a
provisioned atlas and regenerates its FMT-ATLAS-2 census. It requires the ordinary bound
world and authenticated ledger configuration plus four operator-selected inputs:
`FDCARE_ATLAS_ROOT` (the immutable assetbase artifact tree), `FDCARE_ATLAS_MANIFEST`
(the exact core manifest BLAKE3, or that of the list naming a vintage's parts), `FDCARE_ATLAS_VINTAGE`
(snapshot identity), and `FDCARE_ATLAS_SOURCES` (absolute path to canonical FMT-VINTAGE-1
source-manifest JSONL).
The catalog is reconstructed independently of the CSV and must match the crossing's pin;
the producer must match the compiled ingest airlock admission. Every referenced claim
must already be committed and re-derive at the closed ledger anchor. No capture, import,
ledger append, synthetic seeding, scenario application, or artifact repair occurs.

The output includes core, catalog, census and decision-read digests, observation time,
fixture-source count, per-jurisdiction and attribute counts for all nine knowledge states,
non-known access-state counts, decision links, and exact unknown/non-known fractions with
the original cell-count denominator. Counts are decimal strings in the sealed FMT-ENV-1
envelope. Unknown attribute values never enter this output. This census describes declared
attributes in its snapshot and makes no national coverage inference; access metadata is
unranked and grants no permission to acquire data. Fixture sources remain explicitly
labelled and can only be inspected in Sim or Replay (the existing M0 binding gates still
apply). Decision-link counts are zero until a validated decision-read set is supplied.

Filters are exact: `--state US-TX`, `--state CA-ON`, or `--state Unknown` for absent factual
jurisdiction evidence; an exact attribute ID; and a canonical access-state name (a Forbidden
policy is written `Forbidden:<policy>`). An access filter selects complete census rows,
retaining all state/access counts and denominators. Expired Known/Estimated claims become
Stale in the census; expired jurisdiction evidence moves the row to Unknown jurisdiction.
Pages cap both row count and encoded bytes. A continuation binds to the full census,
ledger anchor, world, tenant, filters and original observation time, so advancing the
wall clock does not change the answer mid-page. Changing any bound input refuses 346.
No rows are silently dropped; `page.next_cursor` and a runnable next action expose the rest.

Malformed filters/cursors or missing configuration refuse 346; unavailable source inputs
250; corrupt source catalogs 251; changed crossing/catalog/claim bytes 235; unsupported
source rights 253/257/260/265; wrong-world claims 308; unadmitted producers 514; missing
claim references retain the ledger's refusal. Real remains closed with 325. Source text
and individual site values are never echoed. Tests provision actual filesystem ledgers,
claims, source manifests and crossing bytes, verify envelopes and pagination, check
unknown-value non-disclosure, and compare every input/ledger byte before and after reads.


## M0 atlas node inspection and search (BD-306)

`atlas node show S-<id> [--attr A]` and `atlas search [--kind K] [--state J]`
reuse the same authenticated source catalog, assetbase and read-only ledger inputs as
`atlas gaps`. Both accept `--json`, `--world`, `--limit` and `--cursor`. Node IDs must
use canonical unsigned decimal `S-<id>` spelling and must be discovered in this snapshot.
Invalid selectors refuse 346; absent sites or attributes refuse the atlas access code.

Search kinds are exact: Cemetery, FuneralEstablishment, Crematory, HydrolysisFacility,
NorFacility, CareCentre, TransferService and Combination. A Combination is its own
category and retains its components in output. Jurisdiction filters use exact evidenced
codes such as `US-TX` or `CA-ON`. `--state Unknown` includes rows without a currently
known factual jurisdiction while preserving their actual knowledge state.

`atlas rules list [--json]` prints the filters of `atlas search`, `atlas gaps`, `atlas node
show` and `data gaps`: the flag on each command, the accepted values with their meaning and
what counts as a match. It opens no atlas. The "major cemetery"
threshold is an open owner decision (OPEN-ATLAS-1), so it is listed as undecided and no
command accepts it. An access state describes a source and permits nothing.

Node rows retain source ID/vintage, core lane, access state, rights and complete linked
claims. Location and operator remain authenticated claim references. Attributes render
through `Atlas::render_attribute`: unknown, unavailable and expired values have no numeric
payload; Estimated values retain intervals. The immutable claim keeps its complete
support, evidence and provenance. Basis text remains under `x-fdcare-untrusted`.
Fixture captures remain synthetic even in Replay. The existing persisted FMT-CLAIM codec
still refuses Projected values that it cannot invert; these reads do not expand that
codec or approximate exact decimal values into floats.

Each read uses one closed authenticated anchor. Source capture times, claim availability
and recorded times, and ledger record times including their microsecond uncertainty bounds
must not exceed the observation time (108). Clock sampling follows snapshot acquisition.
No historical reconstruction, distance calculation, catchment or routing is provided.

The default page limit is 50 and the valid range is 1 through 1,000. Continuations bind
the manifest, content, source catalog, anchor, world data, world identity, tenant, vintage,
verb, filters and original observation time. Changed inputs refuse 346. The page limit
may change. Complete rows and their claims are budgeted against the actual sealed 32 KiB
envelope, including provenance, untrusted text and next actions. A single oversized row
refuses 526. Expired/unavailable attribute views retain degraded status and exit 4.

The accessor and real filesystem/process tests cover source integrity, site scoping,
unknown/estimated states, future evidence, cursor substitution, complete bounded paging,
and the absence of writes. Refusal seed envelopes cover missing provisioned inputs only;
they do not certify successful reads or milestone exit gates.

## M0 demand discovery and count inspection (BD-306)

The three M0 reads expose the retained mortality archive through source discovery,
capture discovery and inspection of recorded counts:

```text
demand lanes [--source S] [--limit N] [--cursor TOKEN]
demand vintage list [--source S] [--limit N] [--cursor TOKEN]
demand show --geo G --basis B [--source S] [--as-of T] [--limit N] [--cursor TOKEN]
```

All accept `--json` and the ordinary bound-world selector. With `FDCARE_DEMAND_CONFIG`
unset, the commands inspect committed aggregate Tape captures as described below.
An explicit `FDCARE_DEMAND_CONFIG` uses the existing `fdcare.demand-read/1` aggregate or `fdcare.native-demand-read/1`
native WONDER profile, with the same five configuration fields, immutable capture
layouts, source-admission checks, complete manifest list and independently pinned
archive digest documented under [demand revisions](#m0-demand-revisions-bd-045-demand-portion-of-bd-306).
Original Canadian captures use the separately described
[`fdcare.native-statcan-read/1` profile](#original-native-statcan-captures), which preserves
their source support and does not accept a Residence/Occurrence basis.
Each configured inspection or revision request reads the selector file once. The reader
uses that same validated profile, world, archive root, replay digest and manifest set
throughout the request. A later request reopens the configuration and checks its own
archive against any continuation. All three profiles check the remaining byte budget
before reading each object.
No additional data import is needed. Empty, whitespace-only, non-Unicode and
relative selectors refuse with 346. Missing files retain 250 and unknown profiles
retain 251. No invalid selector permits fallback to Tape, including on a cursor
continuation. Explicit ledger endpoint selection with
`--from tape:... --to tape:...` remains a revisions operation. Configured archive
reads require no ledger head and emit an empty anchor with Unknown
freshness. The existing M0 world-binding gates still apply; Real refuses 325.

`--source` accepts `1.02` for the supported WONDER source or one exact lane:
`wonder-provisional-residence` or `wonder-provisional-occurrence`. The source ID leaves
both bases available to discovery; a lane limits the selection to that basis.
`demand show` requires `--basis Residence` or `--basis Occurrence` (lowercase spellings
are also accepted), and never combines them. An explicit source lane that disagrees
with the requested basis refuses 101. `--geo` is an exact retained aggregate region,
or an exact five-digit county FIPS code in the native profile. Invalid or missing
selectors, positional arguments and unsupported options refuse 346. Supply each
source, cursor and limit once per command. Repeated selectors refuse 346 before
the reader chooses a Tape or archive path. Page size may change between calls.

### Discovery records and source support

`demand lanes` returns each selected supported lane, its typed basis, number of
configured eligible vintages, latest eligible capture, and whether whole-lane
protection withholds numeric counts. A supported lane with no retained capture is
Missing. `cube_end` reports the latest retained month only for a native capture;
it remains null for an aggregate capture. `next_expected` is always null because
these inputs do not establish a release schedule. Availability of a local archive
never establishes live source freshness: the lane is Unknown unless it is Missing
or Stale.

`demand vintage list` returns exit 4 and `selection_state = Missing` when the selected
WONDER lane has no retained capture. The empty page has no capture-specific rights
action. Configured captures appear in deterministic source and vintage order, using
the original release lower bound for aggregate captures and the typed civil
data-vintage date for native captures. Aggregate vintage strings remain opaque and
are not sorted as dates. Capture metadata carries the manifest, content and terms
digests, fetched time, edition, population vintage, rights digest, original capture
freshness and conservative read-time freshness. Native metadata additionally retains
the normalized snapshot digest, canonical lineage, county-catalog SHA-256, and all
five original input digests. A native data-vintage date supplies no publisher release
clock, so its release bound remains null.

`demand show` selects the latest eligible capture for the requested basis and returns
its rows for the requested geography. Aggregate support retains the exact question,
slot, measurand, region, horizon and population vintage; an opaque slot is not
reinterpreted as a calendar month. Native support retains county/month, published
query-support digest, county-catalog SHA-256, edition and population vintage. Query
criteria must already be established by the native parser (725 when unavailable).
Count inspection does not infer query criteria, mix population exposures or export
source rates. `data.reliability` is explicitly Unavailable.

### Historical availability and disclosure protection

`--as-of T` accepts canonical signed UTC Unix seconds, with no leading plus sign or
zero padding, and cannot exceed the original observation time. The selected capture
must have `fetched <= T`; an aggregate capture must also have its retained release
lower bound at or before T. Native selection uses the latest typed data vintage
among captures actually available by the cut. The default cut is the observation
time. `data.demand.as_of`, `observed_at` and `historical` distinguish the requested
cut from the time at which the complete archive was authenticated.

Every configured capture is authenticated at the original observation time before
source, geography, historical-cut or pagination filters. Captures fetched after that
observation are refused. A later capture may provide disclosure protection for an
earlier cut, but cannot supply that cut's numeric value. Suppressed death counts in
either profile protect the entire corresponding source lane across all retained
vintages and selectors. The native mortality markers `Suppressed` and `*` both retain
that suppression. Native Withheld instead describes a suppressed population
denominator: it is never exposed or converted to a mortality suppression interval,
and cannot support a rate. The profiles do not establish
a safe overlap hierarchy for complementary queries. Filtering out a protected
vintage, geography or page cannot expose its lane's otherwise observed counts.

Missing captures yield selection state Missing. An available latest capture with no
matching geography rows yields Absent; the reader does not search older captures to
revive a value. Source states remain explicit: aggregate Withdrawn and SourceGone,
and native Missing and NotApplicable carry no numeric claim. Suppressed rows remain
suppressed; otherwise observed rows on a protected
lane become Protected. Exact zero is preserved when genuinely observed. Stale reads,
unavailable selected counts and absent count results use degraded exit 4. Aggregate
staleness uses the original release lower bound and maximum age, so recapture cannot
freshen an old release. Native freshness retains the source's stale marker without
inventing a release clock. Other read-time freshness remains Unknown.

### Typed output and bounded continuations

Every emitted count has an exact interval claim in `data.claims`, referenced from its
row. The unit is `count:deaths`, and support identifies the exact recorded source
selector. Evidence is `Assertion(Extraction)`, Color Red, KnowledgeState Known and
Uncalibrated: Known describes the extracted recorded value, without promoting source
authentication to publisher attestation, source QA/QC or measured-world truth.
Provenance includes the archive and selected manifest, content/terms or all native
lineage inputs, edition and licence/source lanes. Sim output remains labelled
synthetic. Unavailable/protected values never receive numeric claims. Counts from
1 through 9 refuse 255 if they reach exact rendering; integers above 2^53 refuse 723
instead of rounding. These commands compute no rates, forecasts or nowcasts.

Both profiles use `data.demand.source_mode = "pinned_archive"`, with
`data.demand.profile = "aggregate"` or `"native_wonder"`. Output retains the archive
and world-data digests, query selectors, selected capture, selection state and
matching/returned row counts. `--limit` defaults to 50 and permits 1 through 1,000.
Each page reserves at most 16 KiB for complete rows plus their full claims; the final
sealed FMT-ENV-1 envelope must also satisfy the 32 KiB cap. An oversized single row
refuses 526. The list continuation and runnable next action carry the remaining rows.

Configured archive cursors (`inspect1`, `demand1`, `native1`, `statcan1`) check
the next row position against the original query and observation time. Live
observations preserve microseconds. Explicit `--as-of` cutoffs still take whole
Unix seconds. If a saved cursor predates position checks or its position was
edited, restart the read without `--cursor` after refusal 346. Page size and
position do not participate in claim identity.

An `inspect1` cursor binds the complete archive, world data digest, world identity,
optional `FDCARE_TENANT`, verb, source/geography/basis/cut filters and original
observation time. Changing those inputs refuses 346; the page limit may change.
Advancing the wall clock does not change the selection or freshness within a
continuation. Existing aggregate/native input, source privacy, terms, rights and
integrity refusals remain in force even for captures outside the historical cut.
Reads perform no file, capture, ledger, witness or public-release writes.

Process tests provision the actual aggregate and native archive layouts and exercise
discovery, count provenance, historical availability, latest-row absence, zero,
suppressed history, withheld population, stale releases, cursor substitution, input corruption and complete
byte-bounded pagination. Their native fixtures preserve original query and five-input
provenance rather than converting county/month rows into aggregate selectors.

### Inspection of committed Tape captures

When `FDCARE_DEMAND_CONFIG` is absent, all three commands use the existing bound-world,
`FDCARE_STORE_ROOT`, `FDCARE_STORE_KEYS` and `FDCARE_TENANT` configuration. A single
closed anchor authenticates all provisioned cells. Every retained aggregate source
capture across the seven admitted Tape lanes is authenticated before any display
filter, even though demand inspection selects only provisional WONDER residence and
occurrence captures. The read verifies each original manifest, source payload and
terms document. The bounded history permits at most 1,024 captures, 128 MiB of verified
source inputs and 250,000 mortality observations. A provisioned empty Tape reports
Missing; an unprovisioned, corrupt or unbacked Tape refuses.

The source, basis, geography and historical selectors retain their aggregate meanings.
A capture is historically eligible only when its original release lower bound, fetched
time and every record in its transitive committed dependency closure precede the cut.
Committed availability uses the upper timestamp uncertainty bound, including cross-cell
ancestors; backdating a Tape entry cannot make later source evidence available earlier.
Every record in the complete anchor must also be no later than the observation time
(108). Source suppression in any retained vintage protects its entire corresponding
lane before geography, historical-cut and page filters. Missing or withdrawn latest
rows never resurrect older counts. Release age uses the stricter source or retained
age limit; a new capture of an old release does not refresh it.

Tape output uses `data.demand.source_mode = "authenticated_tape"` and includes the
real closed anchor, world-data digest, archive digest, authenticated capture totals,
source manifests, original content and terms pins, and committed availability bounds.
Numeric extraction claims additionally identify the Tape record. These are retained
source counts with Red/Assertion evidence and Uncalibrated status. Source freshness
remains Unknown unless the retained source state or original release age establishes
Pending or Stale. Missing, protected, pending, stale and unavailable selections use
degraded exit 4.

Current Tape lane and vintage pages offer `data rights show` for a displayed capture.
Each retained basis on a Tape `demand lanes` page also offers a separate
`demand vintage list` command. Its row-zero cursor binds the exact lane,
closed anchor, world identity and data digest, tenant and observation time.
The vintage reader reopens all source documents before returning the first
page. A changed snapshot, basis or verb refuses the cursor. A pinned archive
cannot accept a Tape cursor. Page size can change across these reads.
When an eligible pair ends on the page, `demand revisions` names that capture and
its immediately preceding release on the same lane, even across a page boundary.
The pair must share a population vintage and increase in release time, capture
time and Tape sequence. The page continuation stays first. Historical and
geography-filtered reads never suggest a broader comparison. Following an action
rechecks the current ledger, including any later suppression and terms changes.

The `tapeinspect1` continuation binds the complete anchor, archive, world data, world
identity, tenant, verb, selectors, original observation time and next row position.
The same position and clock checks apply to `data status` and Tape-backed
`demand revisions`. Live observations retain microseconds. A cursor issued before
position checks were introduced, or one with an edited position, returns 346.
Restart without `--cursor` in that case. Keep filters unchanged across pages.
Changing `--limit` preserves claim identities. Each complete row and all its claims are tried against the
actual sealed 32 KiB envelope including next actions and provenance. One oversized
row refuses 526. These reads perform no capture, import, repair or ledger write.
Real filesystem/process regressions cover committed discovery and provenance, historical
dependency clocks, no resurrection, whole-history protection, original-input tampering,
recapture age, empty versus invalid stores, complete paging, cursor identity, future
evidence and explicit configuration precedence.

## M0 demand revisions (BD-045; demand portion of BD-306)

`demand revisions [--lane L] [--geo G] [--since V] [--limit N] [--cursor TOKEN]`
reads existing operator aggregate, native WONDER or native StatCan mortality captures
without changing the archive.
`FDCARE_DEMAND_CONFIG` selects an absolute path to a bounded TOML configuration
with exactly these fields:

```toml
schema = "fdcare.demand-read/1"
world = "sim:W-demand"
ingest_root = "/absolute/operator/captures"
archive_digest = "<DemandArchive::replay_digest() for the complete manifest set>"
manifests = ["<canonical manifest BLAKE3>", "<another canonical manifest BLAKE3>"]
```

The world must match the resolved operator world catalog. Manifest files use the
existing aggregate snapshot writer layout (`manifests/<digest>.jsonl`), with
content and terms under `objects/<digest>`. Each canonical manifest and both
objects are authenticated before admission; the complete archive must match the
independently selected replay digest. Reads reject symlinks, changed files, unknown
configuration fields, duplicate pins, missing inputs, and captures later than the
query's observation time. The archive is bounded at 1,024 captures and 128 MiB of
source inputs; individual reads retain the shared codec's tighter limits.

All configured vintages enter the archive before display filters. A suppressed cell
in any configured snapshot withholds every numeric comparison on its lane, including
other selectors and comparisons whose endpoint counts were observed. The aggregate
profile has no overlap or margin hierarchy with which to prove that other rows cannot
disclose complements. This protection runs before `--geo`, `--since` and pagination.
Revisions
compare adjacent configured releases in source release-time order, without inferring
missing publisher releases. A 12-to-11 change reports zero additions and one removal;
the split is Derived and its cause Unattributed. NewlyPublished, NoLongerPublished,
Unavailable and Protected remain separate states. Protected steps contain no numeric
delta, original count, or inferred value. Residence and occurrence never mix, nor do
population exposures.

`--lane` accepts the provisional residence or occurrence lane. `--geo` selects an
exact source region. `--since` requires one lane and names an actual configured
vintage; comparisons start with that vintage. Pagination bounds encoded page bytes
as well as row count, including the full typed claim payload for each rendered step.
Added and removed counts are Derived claims referenced by each step, with units,
declared selector support, source clocks and pinned source provenance; decimal
strings in arbitrary data fields do not stand in for quantitative claims.
Continuations pin the complete archive, world data digest,
world identity, optional tenant, all filters and original observation time. Changing
a bound input refuses 346. The next action preserves these query arguments.

Sealed FMT-ENV-1 output identifies `data.demand.source_mode = "pinned_archive"`
and carries the archive identity, exact source support, manifest,
edition, population vintage, capture/release clocks and rights digests. Capture-time
freshness remains explicitly historical. A file archive supplies no authenticated
ledger head, so the anchor is empty with Unknown freshness. This read creates no
witness or source-currentness claim, and provides
no rates, forecast registration or public release authority. The existing M0 binding
gates still apply, and Real remains closed with 325.

Missing configured inputs refuse 250, malformed captures 251, changed pins 235, an
incompatible source basis 101, exposure mixing 726, and protected exact source counts
255. Source terms and rights checks retain 260/265. Invalid invocations use 346 and
configuration for a different world uses 308. Every success/refusal is read-only;
integration tests exercise real snapshot files and compare bytes before and after.

### Original native WONDER captures

The same command and `FDCARE_DEMAND_CONFIG` variable also accept the existing native
`wonder-snapshot` capture layout. The configuration selects that input profile explicitly;
it has the same five fields and no source-registry override:

```toml
schema = "fdcare.native-demand-read/1"
world = "sim:W-demand"
ingest_root = "/absolute/operator/native-captures"
archive_digest = "<NativeWonderArchive::replay_digest() for the complete manifest set>"
manifests = ["<canonical manifest BLAKE3>", "<another canonical manifest BLAKE3>"]
```

Each native manifest comes from `manifests/1.02/<digest>.jsonl`; its canonical lineage
and all five original inputs are reopened from `cas/blake3/<first-two-hex>/<digest>`.
The lineage must use the native capture transform, NotDerived ODbL class and exact
ordered roles: TSV as ValueSource, then the interpretation sidecar, county catalog,
terms and captured source registry as Selection inputs. The manifest, lineage and
every original input are bounded and hashed before the shared native parser and
`NativeWonderArchive` authenticate their full agreement. The current source admission
comes from the binary's reviewed `registries/sources.toml`; a captured registry cannot
replace it. All configured captures are loaded before any display filter or page.
Missing files refuse 250, changed bytes or archive pins 235, and noncanonical or
inconsistent inputs 251. Source privacy, terms and rights refusals remain in force.

Native comparisons use adjacent configured source data vintages, ordered as civil
dates. They require identical published query support, county catalog, source edition,
residence/occurrence basis and population exposure. Missing query criteria refuse 725;
an edition change refuses 271, changed query/catalog support refuses 251, and exposure
mixing refuses 726. `--geo` selects an exact five-digit county FIPS code. `--since`
requires `--lane` and an actual configured `YYYY-MM-DD` source vintage. A county/month
is never reinterpreted as an aggregate region/age/sex selector. Suppressed deaths in
any configured native capture protect the entire corresponding source lane
before filters and pagination, even across different query criteria. The captured
criteria do not prove that different queries have disjoint or safe complementary
support. Missing, absent, withdrawn and protected counts remain distinct from zero.

FMT-ENV-1 identifies this mode as `data.demand.source_mode = "native_wonder_archive"`.
Each numeric step references two complete Derived count claims for minimal net
additions and removals. Claim support is the digest of the native series, including
its county/month, query criteria, county catalog, edition, source basis and population
vintage. Provenance retains both manifests, their canonical lineages, all five original
input digests and the current admission-registry digest. Rows carry original source
states and normalized snapshot identities; source rates are not exported or assessed.
The source data vintage is not a publisher release clock: `release_time` stays null,
capture status stays OperatorProvided, and freshness is HistoricalCaptureOnly. The
anchor remains empty/Unknown and publisher witnessing is NotAssessed. Native reads do
not create a crossing, capture, ledger entry, forecast or public release permission.

The native archive retains the 1,024-capture and 128 MiB total input bounds, including
lineage and compiled admission bytes, and the existing parser's tighter per-input
limits. `verified_bytes` counts each authenticated input for each configured capture,
including shared CAS objects checked again. Pages reserve at most 16 KiB for complete
rows plus their claims inside the 32 KiB envelope. Native continuations are distinct
from aggregate/tape continuations and bind the archive, admission, world data, world,
tenant, all filters, original observation time and protection policy. Input changes
refuse rather than silently restarting a page. These reads attest only to the pinned
configured capture set, without asserting that unknown publisher history is complete.
Binary integration tests exercise the retained native layout, net removals and exact
zero, missingness, hidden historical suppression, query/edition/exposure mismatches,
every retained input's tampering, bounded complete pagination and read-only behavior.

### Original native StatCan captures

`demand lanes`, `demand vintage list`, `demand show` and `demand revisions` also read
the original `statcan-snapshot` capture layout. The configuration has the same five
fields and explicitly selects the native Canadian profile:

```toml
schema = "fdcare.native-statcan-read/1"
world = "sim:W-demand"
ingest_root = "/absolute/operator/native-statcan-captures"
archive_digest = "<NativeStatCanArchive::replay_digest() for the complete manifest set>"
manifests = ["<canonical manifest BLAKE3>", "<another canonical manifest BLAKE3>"]
```

The loader reads canonical V2 manifests from `manifests/1.22/<digest>.jsonl` and their
canonical lineage from `cas/blake3/<first-two-hex>/<digest>`. The exact ordered inputs
are the full-table CSV as ValueSource, followed by WDS metadata, terms and the retained
source registry as Selection inputs. The transform is the original native StatCan
capture transform and its ODbL class must be NotDerived. It rehashes all four original
inputs, reconstructs the full producer manifest through `NativeStatCanArchive`, and
requires the complete archive to equal the independently configured digest. Current
source admission comes from the binary's reviewed registry, with no runtime override.

The entire configured manifest set is authenticated before geography, history or page
filters, including input captures that cannot contribute a displayed value. Configured
capture times must not exceed the original observation time. Absolute paths are
required and symlink ancestry is rejected. The bounds are 1,024 captures, 250,000 native
cells, 128 MiB total verified input bytes, 64 MiB per CSV, 1 MiB per WDS metadata or
terms document, and 2 MiB per retained registry, with tighter manifest and lineage
bounds. The byte total includes compiled admission and repeated verification of shared
CAS inputs. Missing inputs refuse 250, changed pins 235, malformed or noncanonical
inputs 251, incompatible captures 248, changed terms 260 and different-world
configuration 308. No input is repaired or imported during these reads.

Discovery accepts source `1.22` or exact lane `statcan-13-10-0768`. `demand show`
requires `--geo` matching an exact source `GEO` or `DGUID`; names containing spaces are
valid. The original reference week, geography, DGUID, age, sex, vector and coordinate
remain the support. Native captures do not declare Residence or Occurrence, so `--basis`
refuses 101 and every basis field remains null with `UnavailableFromNativeSource`.
Neither geography nor a retained population-vintage declaration establishes a rate
denominator. `data.reliability.state` is Unavailable.

```text
demand lanes --source 1.22 --json
demand vintage list --source statcan-13-10-0768 --json
demand show --geo Ontario --json
demand show --geo 2021A000235 --json
demand revisions --lane statcan-13-10-0768 --geo Ontario --json
```

Native captures are ordered by WDS release time, then fetched time and manifest digest.
A late recapture of an old release cannot replace a newer release. `demand show
--as-of T` uses canonical UTC Unix seconds and selects only captures whose source
release and fetched time are both at or before T. The latest eligible capture supplies
the selected rows; absent rows do not search backwards for a value. `--since` on
revisions names an exact retained native vintage. Comparisons retain native vector/week
identity and reject incompatible support or population-vintage changes (251/726).

The whole retained lane supplies disclosure protection before all filters. Any native
confidential `x` cell or program-protected observed count of 1 through 9 withholds all
numeric count and revision output for that lane, including earlier cuts. The native
`x` marker does not assert a `[0,9]` interval. Original source-state labels, quality,
symbols and termination markers remain explicit. Derived protection changes the view,
not the original source-state labels. An unprotected observed zero is exact; rounded
zero, missing period, not available, not applicable and unreliable values remain
state-only. Counts above the exact 2^53 envelope representation refuse 723 instead of
rounding. Known recorded counts use Red/Assertion(Extraction), Uncalibrated World
claims; permitted net additions/removals use Red/Derived claims with both original
captures. Sim remains synthetic. These claims do not establish measured-world truth.

`data.demand.comparisons` distinguishes Completed, NoMatchingSupport and MissingHistory
for revisions. Its fixed-size totals count selected source-cell comparisons, not deaths.
Every unchanged comparison with matching support is a normal paginated `Unchanged`
row with both endpoint manifests and no invented mortality claim. Changed rows retain
their original endpoint states and report nonnegative net additions/removals only when
both values are permitted observed counts. Missing or published/disappeared endpoints
do not imply zero. The comparison digest does not change merely as observation age
changes; the separate query identity binds that observation time.

Freshness uses the native cube-end clock: the source is stale when its age exceeds
45 days, not on day 45. A recapture cannot refresh that clock. Both endpoints of each
selected revision comparison contribute freshness before changed-row filters, including
an unchanged pair or a pair with no matching geography. Protected, stale, absent or
unavailable count selections are degraded. A fresh, unprotected completed comparison
with zero changes succeeds. The empty archive anchor is Unknown or Stale and makes no
ledger-currentness claim.

Output identifies `data.demand.source_mode = "pinned_archive"` and
`data.demand.profile = "native_statcan"`. Each page retains the source manifests,
four original input pins, lineage and rights digests, compiled source-admission digest,
archive/world identities, original observation time and requested cutoff. A `statcan1`
continuation binds the complete archive, world data, world, optional tenant, verb,
selectors and original observation time; changing them refuses 346. The page limit may
change and remains in 1..=1,000, default 50. Complete rows, claims, endpoint manifests
and next actions are budgeted against the actual sealed 32 KiB envelope; a single
oversized row refuses 526. No unbounded list of comparison metadata bypasses pagination.

Real filesystem/process fixtures cover all four commands, exact native support,
original-input provenance and tampering, historical availability, no resurrection,
whole-history protection and original source states, observed versus rounded zero,
the 45/46-day boundary, old-release recaptures, complete count/revision pagination,
cursor identity, incompatible support/exposure, exact-number limits, and unchanged
comparison provenance and freshness. Native captures are synthetic mechanism fixtures;
they provide no publisher or milestone-gate evidence.

### Authenticated tape comparisons

`demand revisions --from tape:<entry-digest> --to tape:<entry-digest>` selects the
committed captures discovered by `tape show`. Supplying either flag selects this
mode and requires both. It uses the existing `FDCARE_STORE_ROOT`,
`FDCARE_STORE_KEYS`, `FDCARE_TENANT` and resolved world catalog; no archive
configuration is needed. Archive display filters `--lane`, `--geo` and `--since`
cannot be combined with the explicit tape pair. Both modes share `--limit`,
`--cursor`, `--json` and `--world`.

The reader opens the provisioned filesystem store read-only, closes one anchor
over every configured cell and authenticates the tape at that anchor. It samples
the read clock after closing the anchor. Every committed record's timestamp plus
uncertainty must be at or before the comparison clock, including records outside
the chosen pair. Continuations keep their original clock. Later evidence refuses
234 even when both selected captures have earlier timestamps. Each capture
on the selected lane must retain its original content and terms documents as
authenticated dependencies of its manifest and tape record. All of those documents
are reopened, bounded, rehashed and decoded with the shared source codec. The full
tape entry must match the retained manifest, including population vintage, snapshot,
capture time, release availability, endpoint and source state. Metadata-only tape
entries are not measurement evidence and cause refusal even outside the chosen pair.
This read creates no claim commits, imports, captures, witness attestations or seeding.

The verified original byte triples enter the same `DemandArchive` as the file mode.
The two captures must share source, provisional WONDER residence/occurrence basis
and population vintage, and be adjacent in authenticated release-availability order.
Both sequence and capture time must increase. Full selected-lane history participates
in protection before comparison or pagination, including captures outside the pair.
The current adapter admits neither StatCan nor a native publisher payload. A source
manifest hash alone does not authenticate an outcome or establish publisher assent.

In `data.demand.source_mode = "authenticated_tape"`, an observed 12-to-11 comparison
has four typed `data.claims` intervals: before 12, after 11, minimal net added 0 and
minimal net removed 1. Rows reference those claims by ID. Claims carry units, exact
declared selector support, source clocks, Derived evidence, Amber color, Uncalibrated
status and the actual record, manifest, content, terms and complete-history digests.
Sim provenance remains explicitly synthetic. The minimal net split does not identify
gross corrections or a physical cause. Exact zero stays observed zero. Missing,
withdrawn and source-gone values are never imputed, and NewlyPublished,
NoLongerPublished and Unavailable remain distinct. Protected numeric comparisons
carry no claims, intervals, original counts or deltas.

Output carries the actual closed anchor, archive/history/world-data identities and
source edition/population context. Freshness uses authenticated release availability
as a conservative lower bound, together with the recorded lane state; recapturing
an old release does not refresh its age. Stale or protected/unavailable comparisons
return a valid Degraded envelope with exit 4. The read does not infer a publisher's
exact release date, reporting lag or rate reliability. Both modes expose
`data.reliability` as unavailable without source rate metadata, and `data.world_support`
as unavailable because the bound catalog does not attest Ordinary or Stressed support.
World identity and its data digest remain explicit; missing support metadata never
defaults to Ordinary.

The comparison lane is bounded at 64 captures and 250,000 observations. Both
provisional WONDER bases share source 1.02. Their terms are checked together
within 1,024 captures and 128 MiB of original documents. A terms change on either
basis refuses 260. Only the selected lane contributes counts, suppression and
revision adjacency. `history_captures` and `verified_bytes` describe that lane.
`terms_history_captures` and `source_verified_bytes` cover both bases.
Display pages count both row bytes and all typed claim bytes toward
their budget. Continuations bind the pair, complete history, every closed anchor
head, world identity/data digest, tenant, release policy and original observation
time. No cursor bypasses changed protection or omits remaining rows. Boundedness and
missing/corrupt retained source documents use 235; inconsistent tape/manifest metadata
or reversed capture chronology use 234; absent captures use 250; non-adjacent releases
use 251; mixed basis uses 101 and mixed population uses 726. Source count, terms and
rights refusals retain 255/260/265. Malformed or mixed-mode inputs and changed cursors
use 346, and the existing Real guard remains 325.

Binary integration fixtures construct actual durable content/terms/manifest dependencies
and tape records, then verify typed signed/zero counts, complete-history suppression,
missing-value states, capture integrity refusals, bounded continuation and stale releases.
They compare every input and ledger byte before and after a read. These are synthetic
mechanism fixtures and are not live source captures or gate records.

## M0 retained-source rights inspection (BD-228; data portion of BD-059)

`data rights show --artifact tape:<entry-digest> [--sink S]` inspects an aggregate
source capture already committed to the selected world/tenant ledger. The selector
is the exact canonical ID returned by `tape show`; an arbitrary CAS digest does not
identify an authenticated capture or choose between captures with different rights.
The command uses the existing world catalog, store root, cell keys and tenant
configuration. It neither creates a store nor writes records, objects or repairs.

The reader closes an anchor across every provisioned cell before sampling the
observation clock. If any committed record's timestamp plus uncertainty exceeds
that clock, inspection refuses 234 before returning a label. Equality is valid.
The reader opens the tape at that anchor and calls `read_source_capture`.
The original manifest, source payload and
terms must have the recorded content hashes and committed dependency chain. The
complete tape entry must match the manifest, and shared source policy revalidates
the declared rights and lane. Merely hashing a weakened label into a new manifest
does not admit it. Reads retain the source codec's manifest/content/terms limits
and the envelope's 32 KiB ceiling; observations and raw terms are never rendered.

Sealed output under `data.sources` contains the retained source identity, edition,
population vintage, capture and release-availability clocks, verified document
digests, exact rights components, storage placement derived by the firewall and
the authenticated dependencies. The isolation digest binds the artifact, rights,
compiled distribution policy, complete anchor, world data and world/tenant partition.
The command provides no publisher witness or independent source interpretation.

The reader authenticates retained captures across lanes with the selected Tape
source slug, including the selection once, within 1,024 captures and 128 MiB of
original documents. An exhausted budget or damaged dependency refuses 235.
Only distinct terms digests for the same original manifest source ID count as
a change. This includes both WONDER lanes and keeps separate issuers distinct.
Even a return to the first digest leaves the change visible. On a change,
`terms_history` reports `ChangedForSource`, `terms_refusal_code` reports 260 and
the command exits 4 with a `why 260` action. The retained components, digest,
placement and freshness stay intact. Flow checks join the terms status with
Unconfirmed and preserve any existing hold. Higher-priority refusals such as
259 for public release still apply. Otherwise the history reports
`UnchangedInRetainedHistory` and the terms refusal code is null.

Without `--sink`, all eight registered sinks are inspected for both Raw and Derived
encodings on the Read path. `--sink` selects `fixture`, `fa_outbox`, `mcp_payload`,
`log`, `error_text`, `agent_context`, `public_release` or `upstream_patch`. Results
come from the existing `FlowCheck` guards. A label refusal remains a structured
per-destination result with its code, guard and `why` action; the inspection itself
can succeed. An Allow result only describes the label check. Every result explicitly
leaves payload checking, release-view validation and execution authorization false.
The hypothetical Derived check does not create or certify a derived artifact.
M0 distribution targets remain closed under ODR-07.

The Tape branch supports the admitted aggregate capture profile. That profile
contains no FMT-LINEAGE-1 derivation node or ODbL release bundle, so `lineage_node`
and `odbl_class` remain null with an explicit scope explanation. Artifacts that do
have a node are read with `atlas:<digest>`, below.

Historical selections, stale source availability or non-current source states
return Degraded with exit 4 while retaining their original rights. A recent
recapture cannot refresh an old release's availability. The authenticated local
anchor remains Current independently of source freshness. Future capture clocks
refuse 234; missing, unbacked or corrupted captures refuse 235 (exit 8); weakened
rights or a disagreeing storage lane refuse 265 (exit 7). Shared source terms,
count and codec refusals retain their registered codes. Malformed selectors or
sinks use 346; world/tenant configuration and the Real closure retain their normal
guards, including 325. Ordinary successful inspection exits 0.

Twelve binary integration fixtures cover public and suppressed labels, destination
filtering, complete-anchor identity, historical/stale and future captures, missing
dependencies, tampering of all three documents, authenticated semantic label
weakening, partition isolation and unchanged store bytes. Two unit fixtures cover
canonical selectors and the closed M0 distribution policy. The separate golden is
an explicit absent-capture refusal-format fixture, not a successful source read.

### Native archive rights and capture lineage

`data rights show --artifact native:<manifest-digest> [--sink S]` inspects a native
WONDER or StatCan capture selected by the existing `FDCARE_DEMAND_CONFIG` profile.
The complete, canonical lowercase digest is the capture identity returned by the
native `demand vintage list` reader. On a nonempty page the rights action
selects the first displayed capture and preserves the world binding. Native
dispatch occurs before Tape/store access and requires no ledger, cell keys,
store creation, capture record, or anchor.
World binding, tenant validation, precise observation clock, and the Real closure
remain enforced.

The existing native loaders authenticate the complete independently pinned archive
and every original input before selecting an artifact. A corrupt unselected
capture still refuses. Current source admission, availability, edition, bounded
input counts/bytes, and exact producer reconstruction remain mandatory. Changed
terms anywhere in retained native source history refuse 260 before output; this
does not weaken the loaders into a permissive metadata read. Unsupported aggregate
configurations and malformed selectors use 346; native loader refusals retain
their registered codes, including 221 for a future declared WONDER vintage and
271 for an unsupported edition.

The bounded, sealed `data.sources` output carries original manifest metadata and
rights, derived storage placement, admission/archive/world data identities, and
the compiled distribution policy. Its `lineage_node` exposes the actual verified
`FMT-LINEAGE-1` digest, transform, recorded ODbL class, and each original input in
producer order with its name, digest, and role. The node is rechecked against both
the authenticated capture and source rights. It describes the native capture
profile; no arbitrary downstream derivation, per-input legal evidence, or ODbL
release bundle is inferred. Source observations and raw terms are not rendered.

WONDER latest selection follows the declared source vintage within the selected
Residence/Occurrence basis and retains captured freshness. StatCan follows
publisher release order before acquisition time, and its freshness uses the
authenticated cube-end age: day 45 is current and day 46 is stale. A recaptured
older release cannot become the latest publication. Historical selections or
stale selected/latest source states return exit 4. The anchor is empty with
Unknown/Stale freshness; `publisher_witness` stays `NotAssessed`. Inspection
identity binds the archive, admission, selected manifest, lineage, rights,
distribution policy, world data, world/tenant partition, observation clock, and
optional sink filter.

The same destination label checks and `why` actions apply as on the Tape branch;
payload checking, release validation, and execution authority remain false.
Native WONDER and StatCan vintage pages offer a runnable rights action for the
first displayed capture, after any pagination continuation. Both actions count
toward the complete 32 KiB envelope bound. Eleven process cases and one selector
unit case cover both authentic native layouts, complete-history corruption and
terms drift, coherent lineage-profile forgery, availability and release clocks,
freshness boundaries, executable paginated actions, world/tenant isolation,
bounded sealed output, and read-only operation without Tape access.

## M0 authenticated source status (BD-059)

`data status [--source S] [--domain D] [--limit N] [--cursor C]` inspects the seven
registered `Section10Lane` lanes in an existing world/tenant ledger. It uses the
world catalog, `FDCARE_STORE_ROOT`, `FDCARE_STORE_KEYS` and `FDCARE_TENANT` settings
described under ledger reads. `SOURCE_DATE_EPOCH` fixes the observation clock for
reproducible reads. The command opens the store read-only and never creates,
acquires, repairs or readmits source data.

```bash
fdcare data status --json
fdcare data status --source cdc-wonder-1.02 --json
fdcare data status --domain prices-labour --limit 2 --json
fdcare data status --domain Unknown --json
```

The supported lanes are provisional WONDER residence and occurrence, StatCan
13-10-0768, SCI/Carriage issuer KPIs, BLS CPI SEGD02, Texas crematory annual and
final annual WONDER. `--source` requires an exact registered source slug, including
`cdc-wonder-1.02`, which selects both provisional bases. `--domain` matches the
authenticated V2 manifest domain exactly; `Unknown` selects missing captures or
legacy V1 manifests, which never recorded a domain. Output includes the original
wire version. No source classification is guessed from a lane name.

The scope is `AuthenticatedAggregateTape`: committed aggregate captures in this
ledger, separately from `FDCARE_DEMAND_CONFIG` archives. Missing means no retained
capture for that registered lane at the closed anchor. It does not mean the source
is globally unavailable or absent from another archive. A successfully authenticated
provisioned tape with no entries produces seven Missing rows. A missing cell,
failed store open, metadata-only entry or unavailable capture refuses 235 instead
of being converted into absence.

The reader closes one anchor across all provisioned cells and authenticates every
retained tape capture before applying source/domain filters or pagination. Original
manifest, payload and terms bytes must match their recorded digests and committed
dependencies. Every capture must match its registered source lane and admitted source
policy. This scan is bounded to 1,024 captures and 128 MiB of verified original bytes,
in addition to the shared per-document bounds; an exceeded history bound refuses 235.
Unrelated or historical bad inputs cannot be hidden by a narrower query.

Observation time is sampled after the anchor closes. The upper uncertainty bound
of every anchored record's clock, plus each capture and release-availability clock,
must not exceed that observation time (108). Freshness uses original release
availability, never the recapture clock, with the smaller of the captured and
registered maximum ages. The registered strict 45-day StatCan boundary remains
intact; tighter historical limits retain their inclusive boundary. Current only
means within this original-release age bound, not that every publisher release was
retained. MonthlyBatchPending stays explicit inside the bound and becomes Stale
after expiry; an explicitly stale capture cannot become current. Recorded capture
state and effective release-age state remain separate fields. The authenticated
ledger anchor is Current independently of source freshness.

`data.sources` carries per-lane availability and age metadata, `source_manifests[]`,
`rights[]`, `freshness_state`, `knowledge_coverage` and the continuation binding.
Manifest metadata includes artifact/record/document digests, capture and release
clocks, source and population vintages, edition, access and wire version. Rights
include their original components and digest, stored lane and firewall-derived
storage class. ODbL derived-artifact classification is null because this read has
no derivation or release bundle. Endpoint URLs, observations and raw terms are
never rendered. `lane_isolation_digest` binds the read query and complete anchor;
`lane_isolation_basis` explicitly scopes it to authenticated registered source-to-lane
checks and does not represent a `lane_sink_matrix` gate certificate.

Each lane has a Red, Uncalibrated Extraction claim about retained source health,
with original document and anchor provenance. Sim claims retain synthetic provenance.
Missing claims are Unknown; pending/stale claims are Stale. Any differing terms
digests anywhere in a retained source's history make its affected claims Conflicted,
including changes across that source's residence/occurrence lanes. No terms are
readmitted. On each affected row, `terms_conflict_artifact` identifies the latest
capture of a conflicted source on that lane. Other rows report null. The rights
action prefers the first such row on the page, even when `latest_artifact` belongs
to a different issuer. State-only claims carry no numeric or categorical known-value payload.
All twelve hard-false envelope assertions remain false.

`--limit` accepts 1 through 1,000, default 50. Complete rows, claims, manifests,
rights and next actions must fit the sealed 32 KiB envelope together. A row too
large to represent refuses 526. Continuations bind the complete ledger anchor,
world data, world/tenant partition, source/domain filters and original observation
time; changed inputs, future cursor clocks and malformed cursors refuse 346.
Degraded status applies to the complete selected result, even on a page containing
only current rows. Any Missing, pending, stale, terms-conflicted or empty selection
returns exit 4. A wholly current selection exits 0. Typed next actions continue the
same query, inspect retained rights or the provisioned Tape head, and explain a
terms-change concern through `why 260` without promoting it into an admission.

With `FDCARE_DEMAND_CONFIG` unset and no domain filter, each displayed retained
provisional WONDER basis with unchanged terms also offers the pinned
`demand vintage list` action described above. Missing and conflicted lanes
have no such action. Both text and JSON output keep geographies, observations
and raw terms out of the command. Vintage inspection applies its own import
limits, terms checks and protection policy.

The source codecs, store authentication and world binding retain their registered
refusals, including Real closure 325. The separate missing-input golden covers
refusal format only; the process fixtures exercise real ledger/CAS inputs and the
binary. This source-status read does not complete BD-059's public-reproduction or
externally blocked source-acquisition work, and establishes no release authority.


## Authenticated data gaps and firewall diagnostics (BD-059, GATE-DATA-01)

`fdcare data gaps [--geo GEO] [--attribute ATTRIBUTE] [--limit N] [--cursor TOKEN] --json`
uses the same provisioned, authenticated atlas input as `atlas gaps`. It accepts
`Unknown` geography explicitly, preserves all nine knowledge states and exact
numerator/denominator pairs, and never converts missing, suppressed or inaccessible
observations into zero. The response under `data.sources` identifies its
`AuthenticatedAtlasCensus` profile, catalog and selection digests, filters and
knowledge coverage. Coverage describes the supplied atlas; it is not a claim that
all national sources or sites have been observed. Access state remains distinct
from knowledge state, and source freshness is not inferred from a successful read.

Both gap commands authenticate the complete atlas before selecting a page. Source
capture, claim availability/recording, and ledger commit times including their clock
uncertainty must fit the retained observation time. Continuations bind the original
observation time, page offset, world, tenant, query and authenticated source/anchor
identities. Changed or cross-command cursors refuse instead of silently restarting
or skipping rows. The shared response remains bounded by the FMT-ENV-1 byte limit.
These are read-only operations; the CLI tests compare the source partition before
and after queries.

`fdcare data verify-firewall --matrix full|arm-a|arm-b|arm-c|arm-d [--out FILE] --json`
runs the existing core guard evaluators against digest-verified policy registries.
The full selection executes 224 lane/sink cases, 384 terms cases, 47 weakening
mutants and nine lineage/terms cases, together with the evaluators' positive
controls. An explicit invalid or empty `FDCARE_REGISTRIES_DIR` refuses instead of
selecting embedded policy. Matrix coverage, expected registered refusal codes and
distribution identities are checked before evaluation.

The sealed `data.firewall` result distinguishes `selected_checks_passed` from
`full_matrix_passed`, reports per-arm counts and registry digests, and always keeps
`ratified_gate_record=false`. A selected-arm success cannot claim the full matrix.
An observed safety escape uses the expected registered safety refusal and exit 7;
false denials or other expectation disagreements use 236/exit 8. A lineage fixture
whose ODbL input is declared non-ODbL is such an escape (266), in arm D and in the
full matrix. A successful
local run supplies diagnostic evidence, not an independently ratified gate record.
Normal bound-world admission still applies.

Optional JSONL diagnostics contain bounded case identities and verdicts, with no
source payloads. Choose a fresh file in a stable directory controlled by the
operator. The writer rejects symlinks, existing destinations and protected source
or registry directories. The checkout's `registries/` and `data/law/tx/` remain protected
even when the operator selects different inputs. On Unix the writer checks the directory
identities of the destination's ancestors so another spelling cannot bypass the guard.
It synchronizes a private staging file and publishes by
an atomic no-clobber hard link, verifying file identity and bounding staging-name
retries. It refuses publication failures rather than reporting an unwritten file
as successful. The path checks are not a sandbox for an adversary concurrently
controlling the parent directory. Tests cover real evaluator counts, selected-arm
scope, corrupt registries, false denials, existing paths and symlink destinations.

`fdcare ask list --repo frankensim|franken_accounting [--limit N] [--cursor TOKEN] --json`
lists the requests registered for one sibling repository in `registries/upstream_asks.toml`.
Each row under `data.ask.asks` gives the priority, the milestone it is needed by, the local
fallback, the citation, the consuming bead and the anchors in this repository. The command
checks the registry digest on every call. A registry whose contents do not match its digest
refuses 235; a missing or malformed one, including a field of the wrong type, refuses 526.
`FDCARE_REGISTRIES_DIR` selects another registry directory; an invalid one
refuses instead of falling back to the embedded copy.

A page holds at most `--limit` rows (50 by default, 1000 at most) and 8 KiB of rows. A
continuation names the registry digest, the repository and the world, and refuses 346 when any
of them has changed. The command opens no sibling repository and sends nothing. The registry
records no upstream answer, so a listed request is not evidence that anyone received or
accepted it.
