# FrankenDeathcare

FrankenDeathcare is a plan for a bottom-up simulation, national digital twin and agent gym for the US and Canadian
deathcare industry. It covers funeral homes, cemeteries, crematories and their assets, preneed contracts, trusts,
workforce, pricing, accounting and capital. The goal is a system in which AI agents can run a deathcare company end
to end at SCI scale, inside a simulator whose consumer-facing outputs, custody chain and reserved legal acts stay
under hard guards.

It is built on [asupersync](https://github.com/Dicklesworthstone/asupersync) and the franken suite: FrankenSim and
its materials database, franken_accounting, fsqlite, fastmcp, frankenscipy and franken_mining. The government
data lane uses free sources from Census, CDC WONDER and NCHS, Statistics Canada, BLS and regulators.
The US research atlas keeps its OpenStreetMap derivative in a separate, owner-only ODbL directory.

**M0 implementation is in progress.** The workspace includes the sealer, ingest closure, CLI and verification
harness. The filed [M0 bundle](evidence/M0.toml) records four historical claims, including the Walking Skeleton
v0 demonstration. Run `xtask evidence-m0` to check whether the bundle still matches the checkout. A valid
partial bundle can still have open exit criteria.

The [v0 demonstration](crates/fdcare-runtime/lab/skeleton_m0.rs) exercises bilateral custody, immutable
replay and receipt generation. It uses stand-ins for the first call, reservation, human act, service
completion and financial event. BD-251 requires the M1 run to replace those five stages.

The 61 active CLI commands cover **59 of the 66 commands in §39.2**. The other two active commands are
`completions` and `key show`. Use `xtask check-allowlist --json` for the current counts and add
`--strict-m0-commands` to list each missing or proposed command with its owning bead. The strict check
refuses incomplete coverage with code 524. Operator-only proposals such as `ledger anchor` and
`demand vintage import` confer no agent or MCP authority.

## US deathcare atlas

Open **`/Volumes/USBNVME16TB/franken_deathcare/L-ODBL/CURRENT/index.html`** from the mounted research
drive. This is the single current edition. Select **Field guide** from either atlas page or
open `guide.html` in the same folder. The searchable [field guide](scripts/US_ATLAS.md) covers
source versions, integrity checks, assumptions, replay commands and archived editions. Each of its
18 worked examples opens the matching study settings in the offline atlas.

Search **US · Facility networks** across the 50 states and DC. Follow a named listing to its source,
compare it with agency records and mapped outlines, then open **County trends** for five years of
population, age and resident death estimates across 3,144 counties and equivalents. **Check gaps** finds
373 counties with reported funeral-service employers and no OpenStreetMap funeral home. Of these,
371 have at least one [Overture Places](https://docs.overturemaps.org/guides/places/) listing that
passes the funeral-service screen.

Open [**Workforce**](scripts/US_ATLAS.md#workforce-and-payroll) to compare monthly jobs, quarterly
wages and annual establishment counts from 2019 through 2025. Select a county from a record or
rank states by changes in employment. **Compare 2025 private employers with listings** finds 32
counties with positive funeral-service establishment counts and neither a screened Places listing
nor a mapped funeral home. Open a county to inspect the broader evidence. Payroll describes the
area as a whole. The atlas leaves confidential jobs and wages undisclosed.

Choose **Compare inventories** to see where the two sources disagree. In **Access lab**, change the
listing criteria, compare cemetery inventories, restrict state crossings or remove a nearby group of
listings together. Expand the death-weighted results to see how the answer depends on where residents
live within each county. Listings can be duplicates, closed businesses or intermediaries. The atlas
cannot establish operating status, actual service volumes or authority to act.

Open [**Road access**](scripts/US_ATLAS.md#road-access) to compare straight-line distance with the
shortest trip over mapped roads. In the default ten-mile test, block group centers representing
18.9 million residents have a nearby funeral listing but no confirmed trip in range. A measured
detour accounts for 9.0 million of them. For the other 9.9 million the model cannot establish a
trip. Remove a listing to see whether a backup is too far away, disconnected or blocked by road
direction. The [offline commands](scripts/US_ATLAS.md#reproduce-a-comparison) read the same
research edition. The Rust `fdcare atlas` commands use a separate, authenticated core atlas.

Open [**Service paths**](scripts/US_ATLAS.md#service-paths) to measure straight-line distances from a
population center to a funeral listing and then to a cemetery or cremation service. Remove either
stop to see which alternatives remain. With the default 10-mile and 25-mile limits, centers
representing 34.4 million residents have several funeral listings that all depend on the same
qualifying cremation listing. Change the screen or the distance limits to see how much of that
result comes from the available records.

Open [**Service journeys**](scripts/US_ATLAS.md#service-journeys) to test both legs over directed
roads. The default 10-mile and 25-mile limits admit a complete pair for centers representing
214.0 million residents. Of those, 44.1 million depend on one listing. Another 92.9 million have
individual backups, yet a [single county loss](scripts/US_ATLAS.md#what-if-a-county-loses-all-its-listings)
could remove every pair. Each center faces its own test. Use [**How close are the backups?**](scripts/US_ATLAS.md#how-close-are-the-backups)
to measure nearby losses, then apply one fixed outage across the map.

Compare two scenarios at the same centers, replay a year of weather or limit growth at both stops.
For a [road closure](scripts/US_ATLAS.md#inspect-a-road-closure), choose `roads.fdc` from the same
`CURRENT` folder when prompted. The inspector can recalculate the original trip and check every
remaining first stop for an alternative. Then select [**Test across the map**](scripts/US_ATLAS.md#who-depends-on-the-same-roads)
to measure which residents would lose a journey, change stops, face a detour or lose an independent
backup. In the Florida example a road exclusion cuts off [one modeled access point](scripts/US_ATLAS.md#does-closing-the-road-act-like-losing-one-listing)
and leaves 4,915 residents without a pair. Suspending a second listing alone costs no one their
last pair. Together the two losses leave **75,143** without a pair. The [16-case comparison](scripts/US_ATLAS.md#which-residents-recur-across-assumptions)
changes the population centers, road entries, approaches and travel limits. Centers representing
**19,741 residents** lose coverage under both shocks in every tested setting.

[**Test limited room**](scripts/US_ATLAS.md#can-displaced-residents-still-find-room) asks how many
displaced residents could fit at both stops while everyone whose original trip still works keeps
their place. **Save this experiment** keeps the center, road IDs, growth, extra room and focus
area in an edition-specific link. Reopen it, choose the road file again and repeat the tests.
These geographic scenarios cannot establish availability, actual demand or operating status.

Open [**What if the stops happen on different days?**](scripts/US_ATLAS.md#how-do-the-service-dates-change-access)
to compare the same-day route with two appointments on their actual simulated dates. Select
**Try the January cold spell** to inspect a Wisconsin center where both appointments must move.
The national calendar shows 77.8 million residents without a pair on the planned dates for a
January 23 arrival. Waiting up to one day before the first stop and two more after the planned
gap brings that count down to 44.6 million. Withholding unknown weather raises it to 51.7 million.

[**Test daily slots**](scripts/US_ATLAS.md#who-can-fit-into-the-same-dates) asks a different question.
In the January 21–27 trial, 9,534 synthetic arrivals lose their original pair. Waiting gives 5,905
of them a geographic option. Only 2,663 fit the modeled room at both stops. Inspect the timetable,
change the competing region or repeat the trial across seeds. These are simulated arrivals and
allowances. The underlying observations provide no daily booking or availability records.

Select [**Try competing services**](scripts/US_ATLAS.md#how-many-appointments-can-both-services-share)
to split the same arrivals between cremation and cemetery journeys. Both services draw on one
pool of funeral appointments. In the January example, testing them separately suggests that 3,488
displaced arrivals could recover. Only **2,794** fit together. Inspect the shared dates, adjust
the historical state cremation shares or leave some arrivals unassigned. The cemetery share is
a scenario assumption. The reader shows a range whenever it cannot verify an exact maximum.
Use [**Save this trial**](scripts/US_ATLAS.md#save-and-reopen-a-scenario) to keep both inventories
and the shares in a local link. To reproduce a trial with an allocation report, reopen the link
in the same edition, reattach the report and select **Test both services**.

Open **Winter lab** to test a widespread disruption on any day of 2025. Compare cold spells and
snow depth, follow a population center to its next available destination and inspect the sites
receiving the largest increases. Switch the treatment of missing readings to see how much the
result depends on uncertain weather. **Daily station history** on a mapped record shows the source
stations, distances and observations behind the scenario. These are hypothetical disruptions.
See [how Winter lab works](scripts/US_ATLAS.md#winter-lab) for the data and assumptions.

The [single-stop capacity experiment](scripts/US_ATLAS.md#how-much-could-nearby-alternatives-absorb) uses the
same atlas from the command line. Set a growth limit per destination, compare the nearest available
site with all options within range, and see how much a state or county could gain or lose when
several allocations produce the same national result.

## Establishment records and service specialties

Use the [offline establishment readers](scripts/US_BOARD_HISTORY.md) to compare Connecticut and Colorado
business credentials across dates, follow New York public cemetery corporations to their locations and
inspect EPA environmental records. **State gaps** ranks missing funeral rosters across the 50 states and DC.
In **Colorado services**, select several specialties to find credential numbers that list them together on
one source row. Check the original status, expiration and action dates before interpreting a match.

Illinois cemetery authorities and exemption categories have a separate owner-only ODbL reader. Neither
reader establishes current operating authority or available capacity. Both are independent of the road
atlas and the authenticated simulation inputs.

## Workspace & implementation overview

| Path | What it is |
|---|---|
| [`Cargo.toml`](Cargo.toml) | Cargo workspace with 10 M0 members including `xtask`. The workspace uses `nightly-2026-08-31` and `fdcare-core` also targets stable 1.100 under `GATE-TOOLCHAIN-01`. |
| [`crates/fdcare-core/`](crates/fdcare-core/) | S0 std-only spine: IDs, `CountCell`, `i128` money & exact-rational units, legal clocks & MMWR/Gregorian calendars, refusal catalog, registry parsers, rights & lane × sink firewall (`GATE-TIME-01`, `GATE-UNIT-01`, `GATE-DATA-01`) |
| [`crates/fdcare-claim/`](crates/fdcare-claim/) | Claim algebra (`FMT-CLAIM-1`), `NL-1..NL-20` monotonic provenance laws, `FMT-ENV-1` sealed envelopes, no-claim lexicon (`GATE-CLAIM-01`, `GATE-ENV-DC-01`) |
| [`crates/fdcare-law/`](crates/fdcare-law/) | Statutory edition kernel (`FMT-EDITION-1`), Texas assumed/synthetic editions, coverage map, verifier route, source watch (`GATE-LAW-VERIFIER-00`) |
| [`crates/fdcare-ledger/`](crates/fdcare-ledger/) | Append-only MAC-chained ledger (`FMT-LEDGER-1`), chunked CAS, anchors, witnesses, forecast registry (`FMT-FCST-1`), §10.4 vintage tape (`FMT-TAPE-1`), replay kernel (`GATE-LEDGER-01`, `GATE-ANCHOR-01`, `GATE-SCALAR-01`) |
| [`crates/fdcare-world/`](crates/fdcare-world/) | World binding (`345`/`308`/`325`/`329`/`524`), authenticated atlas and gaps census, exact demand development and vintage replay, bilateral custody chain & zero-margin schedules (`GATE-CUSTODY-00`, `KA-DC-8`), operations & known-answer kernels (`GATE-OPS-01`) |
| [`crates/fdcare-sealer/`](crates/fdcare-sealer/) | Out-of-process sealer daemon & OS-user privilege boundary (`FMT-SEALER-1`, `INV-P1`) |
| [`crates/fdcare-runtime/`](crates/fdcare-runtime/) | Single `asupersync =0.7.0` runtime boundary (`INV-CX-1`), `FilesystemStore`, and never-shipped `fdcare-lab` harness (`GATE-AS-RUN-01`, `GATE-AS-SEC-01`) |
| [`crates/fdcare-gym/`](crates/fdcare-gym/) | Crate shell and [contract](crates/fdcare-gym/CONTRACT.md) for policy scoring and exploit resistance. Forecast scoring (`GATE-SCORE-01`) lives in [fdcare-ledger](crates/fdcare-ledger/src/score.rs). |
| [`crates/fdcare-cli/`](crates/fdcare-cli/) | `fdcare` CLI (61 active M0 verbs projected from `registries/verbs.toml`; parity checked by `GATE-PARITY-DC-01`), orientation, world binding, reads, forecast & tape verbs, atlas discovery/inspection/gaps, demand discovery/counts/revisions, source status, rights and gap inspection, executable firewall diagnostics |
| [`closures/ingest/`](closures/ingest/) | Isolated `fdcare-ingest` airlock closure (Day-1 snapshotter, WONDER TSV reader, StatCan 13-10-0768 adapter, law-source watch, `assetbase` builders, `FMT-VINTAGE-1` v2) |
| [`registries/`](registries/) | Authoritative curated registries (`verbs.toml`, `refusals.toml`, `formats.toml`, `allowlist.toml`, `reserved_acts.toml`, `airlocks.toml`, `sources.toml`, etc.) |
| [`gate_records/`](gate_records/), [`evidence/M0.toml`](evidence/M0.toml) | Filed M0 gate/audit/e2e records and offline-verifiable M0 evidence bundle (`FMT-EVIDBUNDLE-1`) |
| [`xtask/`](xtask/) | Verification runner, shared deterministic JSONL E2E harness (`target/test-logs/*.jsonl`), parity/envelope/firewall/scope/owner-m0/evidence checkers |
| [`COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md`](COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md) | The plan of record (≈ 20,700 lines, §0–§41 + Appendices A–L). **Generated: do not edit by hand.** |
| [`planning/plan_parts/`](planning/plan_parts/) | The source of the plan: part files, `tools/` (assembler and checkers), `snapshots/` (r0, r1, r2, r4) |
| [`planning/PLAN_SPINE.md`](planning/PLAN_SPINE.md) | The spine: shared types, crate map, refusal-code blocks |
| [`planning/STATE.md`](planning/STATE.md) | Operator status log: what was done, when, and with which checks |
| [`planning/reviews/`](planning/reviews/), [`planning/research/`](planning/research/), [`planning/brenner/`](planning/brenner/), [`planning/idea_wizard/`](planning/idea_wizard/) | Review rounds R1–R4, Phase-1 research digests R1–R8, Brenner passes, idea-wizard distillations |
| [`MOR_CASE.md`](MOR_CASE.md), [`MOR_CLAIMS.jsonl`](MOR_CLAIMS.jsonl), [`MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md`](MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md), [`.mor/`](.mor/) | Modes-of-reasoning analysis: evidence case (E-ids), 128 audited claims, report, run artifacts |
| [`.beads/issues.jsonl`](.beads/) | The beads (`br`, prefix `fdc`): the implementation task graph |

## The plan in one screen

- **Spine (§7–§12):** claims with evidence classes and knowledge states; units, money and legal clocks; identity
  keys; a forecast registry with a vintage tape and proper scores; guards and a refusal catalogue (exit codes and fix
  text); an append-only ledger with CAS, provenance and deterministic replay.
- **Domain (§13–§25):** national atlas and catchments; demand (population, mortality, disposition mix); the case and
  custody chain; operations; arrangement and pricing under the FTC Funeral Rule; cemeteries; preneed; trusts and
  perpetual care; assets and fleet; workforce; capital; law (Texas first); accounting and tax.
- **Agents (§26–§28):** the gym (worlds, scoring, exploit resistance), agency and assurance (reserved human acts,
  mandates, the effect state machine), and the agent surface (`fdcare` CLI, robot docs, capabilities).
- **Substrate (§29–§33):** one asupersync runtime and `Cx`, ≤ 12 crates with scope control, the FrankenSim and
  matdb expansion, the public-data lane, and the franken_accounting bridge.
- **Control (§34–§41):** verification doctrine, the gate register with its arithmetic, decide records and kill criteria,
  the risk register, the OPEN register, milestones M0–M4, work packages and the bead table.

Hard rules hold throughout. Reserved acts (licensed-human acts) cannot be represented for agents. Consumer-facing
bytes come only from the kernel. There is no per-family price discrimination or grief targeting. The Real lane stays
closed (Sim and Shadow only). The custody-harm margin is 0.

### Milestones

| Milestone | Target | Scope |
|---|---|---|
| M0 | months 0–3 | spine, registries, sealer, law, vintage tape and runtime |
| M1 | month 6 | the FS-1 wedge at 8 homes |
| M2 | month 12 | full FS-1, the workbench and the authority boundary |
| M3 | month 18 | the FS-2 cemetery estate and FA posting |
| M4 | month 24 | the FS-3 company with regional books |

Milestones exit on machinery (gate records), not on calendar dates.

## Finding a custody case

With a [provisioned world and ledger](crates/fdcare-cli/CONTRACT.md#finding-forecast-work-and-source-coverage),
start with `fdcare ops snapshot --limit 20 --json`. Read the case IDs in
`data.snapshot.cases`, then pass the selected ID to `fdcare case show <case> --json`.
`fdcare case board --json` lists every open case, the one whose clock runs out first on top;
add `--focus clocks` or `--focus custody` to keep only cases that need attention.
Use `fdcare ops capacity show --json` to browse just the cooler sites.

For the earliest pending handoff, follow the `case show` action in the snapshot.
For other custody alerts, run `fdcare triage --focus custody --json` or `fdcare next --json`.
Keep the complete command, including its world, limit and cursor, even for a single
unit. It opens the page containing the flagged unit. Several alerts can share one page.
If the link expires, refresh the snapshot or triage to locate the unit again.

The snapshot lists cases first and sites afterward. Follow the command containing
`--cursor` for the same verb in `next_actions` until `page.next_cursor` is empty. Counts cover the whole
selection. Each page also shows holds and deadlines for the whole selection. If
`page.protected` appears, its `--protected-after` command continues those warnings
without advancing the rows. Collect the warnings once per snapshot. If the register
changes or a pending handoff becomes overdue, restart with the fix returned by refusal 346.

## Finding forecasts due for review

Run `fdcare triage --focus gym --json` to see the most overdue forecasts first.
Follow the `forecast due` command in `next_actions` to get the full queue at
`data.context.forecast_as_of`, including forecasts omitted from the summary.
The queue lists registrations in ledger order. If `due_forecasts` is unavailable,
check the reason before treating the queue as empty. A clock earlier than the
snapshot's evidence produces `FDCARE-REF-248`.

With a [provisioned world and ledger](crates/fdcare-cli/CONTRACT.md#finding-forecast-work-and-source-coverage),
run `fdcare forecast lanes --json` to see pending work and source coverage. Follow
the suggested `forecast due` or `forecast ledger` commands to inspect a lane at
the same observation time. Missing or stale source coverage returns exit 4 with
the counts still available. Run `fdcare forecast due --json` without a cursor
to refresh the queue across all lanes. If a continuation returns refusal 346,
restart the query without its cursor.

## Inspecting atlas sites

`atlas search` discovers the sites in a provisioned authenticated atlas. Use an exact
site ID from that output with `atlas node show` to inspect its declared attributes:

```bash
fdcare atlas search --kind Cemetery --state US-TX --json
fdcare atlas node show S-1 --json
fdcare atlas node show S-1 --attr capacity --limit 20 --json
```

These commands reuse the atlas and ledger configuration below. Search accepts exact
site kinds, including Combination as its own category, and evidenced jurisdictions
such as `US-TX`, `CA-ON`, or `Unknown`. `fdcare atlas rules list` prints every filter
with the values it accepts and what a match means. Each row retains source and access metadata;
node attributes carry their complete linked claims. Unknown and expired attributes
have no numeric payload, and Estimated values remain intervals.

Both reads authenticate one snapshot and reject source captures, claim availability,
or committed ledger times later than the observation time. Continuations bind the
snapshot, world, tenant, filters and original observation time. Pages include complete
rows and claims within the sealed envelope budget and provide a runnable next action.
These reads inspect retained facts and provenance; access metadata grants no data
acquisition authority. No distances, catchments or routes are inferred.

## Inspecting atlas gaps

`fdcare atlas gaps` regenerates a census from a provisioned core atlas and its authenticated
ledger claims. It reports all nine knowledge states by jurisdiction and attribute, exact
unknown/non-known fractions, source access metadata and snapshot digests. Expired claims
become Stale; absent jurisdiction evidence has its own Unknown row. These counts describe
the selected snapshot's declared attributes and do not establish national coverage.

Configure the normal bound-world and read-only ledger inputs described in
[`fdcare-cli/CONTRACT.md`](crates/fdcare-cli/CONTRACT.md), plus:

| Environment variable | Required value |
|---|---|
| `FDCARE_ATLAS_ROOT` | Absolute path to the immutable assetbase artifact tree containing `core/manifests/`, `core/csv/` and `core/lineage/` |
| `FDCARE_ATLAS_MANIFEST` | Exact BLAKE3 digest of the admitted core manifest; for a vintage in parts, of the list that names them |
| `FDCARE_ATLAS_VINTAGE` | Vintage identity of that atlas snapshot |
| `FDCARE_ATLAS_SOURCES` | Absolute path to canonical `FMT-VINTAGE-1` source-manifest JSONL used to reconstruct the catalog |
| `FDCARE_ATLAS_ODBL_SOURCES` | Only to inspect an ODbL layer with `data rights show`: absolute path to the same kind of file for its share-alike sources |

```bash
fdcare atlas gaps --json
fdcare atlas gaps --state US-TX --attr capacity --json
fdcare atlas gaps --access PublicOnRequest --limit 20 --json
```

Filters select complete rows and preserve their denominators. When a page has more rows,
the envelope supplies `page.next_cursor` and a runnable next action; the cursor preserves
the original observation time and refuses a changed query, atlas or ledger snapshot.
The read authenticates every referenced claim and performs no capture, import or repair.
Fixture sources remain labelled and limited to Sim/Replay. Access metadata grants no
permission to acquire data. Decision-link counts remain zero on this CLI path until a
validated decision-read set is supplied; the world API accepts and pins that set now.

## Discovering mortality captures and inspecting counts

Use `demand lanes` to discover the supported residence and occurrence lanes and
`demand vintage list` to inspect their retained captures. `demand show` reads the latest
eligible capture for an exact geography and basis:

```bash
fdcare demand lanes --json
fdcare demand vintage list --source wonder-provisional-residence --limit 20 --json
fdcare demand show --geo US-TX --basis Residence --json
fdcare demand show --geo 01001 --basis Occurrence --as-of 1700000000 --json
```

With `FDCARE_DEMAND_CONFIG` unset, these commands inspect aggregate captures already
committed to the provisioned Tape, using the same world, tenant and store settings as
`data status` and `tape show`. No second import or archive configuration is needed.
On a Tape lane or vintage page, use the `next_actions` commands to inspect a capture's
rights or compare adjacent releases. A comparison keeps residence and occurrence
counts separate and rechecks terms for the shared WONDER source on both bases.
If the terms changed, `fdcare why 260` explains the hold.

An explicit `FDCARE_DEMAND_CONFIG` selects the aggregate or native WONDER archive
profiles described in [the CLI contract](crates/fdcare-cli/CONTRACT.md#m0-demand-discovery-and-count-inspection-bd-306).
An invalid explicit configuration refuses rather than silently changing the source.
Use the exact region retained by an aggregate capture; native captures require a
five-digit county FIPS code. Residence and occurrence remain separate typed source
bases. `--source 1.02` selects the supported WONDER source; an exact lane name narrows
discovery. A lane that has no configured capture is explicitly Missing.

`--as-of` on `demand show` is a cutoff in UTC Unix seconds. A capture must have been
fetched by that cutoff; aggregate captures also retain their original release bound.
Tape captures additionally require all committed evidence in their dependency closure,
including cross-cell records and timestamp uncertainty, to be available by the cutoff.
The read authenticates the complete selected archive or retained aggregate Tape at its
observation time, before filters. A
retained suppressed death count protects the whole source lane, including when it
was recorded after the requested historical cutoff. Withheld native population
denominators remain unexposed and cannot support rates. A missing latest row or
withdrawn value never revives an older count or becomes zero.

Recorded counts carry exact typed extraction claims, source support, manifests,
edition, population vintage and rights provenance. Their Red/Assertion evidence
describes authenticated source bytes and provides no measured-world validation.
Missing, withdrawn and protected rows carry their states without numeric claims;
an observed zero remains a count. Source freshness remains Unknown unless Stale is
established, and recapturing an old aggregate release does not reset its age.

All three commands paginate complete rows with their claims. Continuations retain
the archive, world data, optional tenant, filters and original observation time;
changed inputs refuse. Tape continuations also bind the complete closed ledger anchor.
Archive pages budget 16 KiB for rows and claims; Tape pages budget complete rows and
claims against the full sealed 32 KiB envelope. Both include a runnable next action.
These reads supply no rates,
nowcasts or publication authority and perform no capture or ledger writes.

## Inspecting mortality revisions

`fdcare demand revisions` compares adjacent authenticated aggregate or native WONDER mortality captures.
It keeps residence and occurrence separate and reports a signed net revision as nonnegative
additions and removals: a count changing from 12 to 11 is one removal. Suppression in any
retained vintage withholds numeric comparisons for that entire source lane before filters
run, including an older vintage omitted by `--since`. The capture profiles do not establish
an overlap hierarchy, so this conservative policy also protects complementary selectors.

Set `FDCARE_DEMAND_CONFIG` to the absolute path of an operator configuration containing the
bound world, existing ingest archive root, complete manifest list and independently pinned
archive replay digest. The exact fields and capture layout are documented in
[`fdcare-cli/CONTRACT.md`](crates/fdcare-cli/CONTRACT.md#m0-demand-revisions-bd-045-demand-portion-of-bd-306).

```bash
fdcare demand revisions --json
fdcare demand revisions --lane wonder-provisional-residence --geo US-TX --json
fdcare demand revisions --lane wonder-provisional-occurrence --since v1 --limit 20 --json
```

Original native WONDER captures use the `fdcare.native-demand-read/1` configuration
profile and the existing native ingest directory. The reader authenticates the exact
TSV, interpretation sidecar, county catalog, terms and retained source registry through
their canonical five-input lineage. Native comparisons retain county/month identity,
published query criteria, source edition and population vintage. They do not infer age,
sex or other query criteria from a county label. A native `--geo` is an exact five-digit
county FIPS code, and `--since` names a configured source vintage as `YYYY-MM-DD`:

```bash
fdcare demand revisions --lane wonder-provisional-residence --geo 01001 --since 2026-11-01 --json
```

For captures already committed to a provisioned ledger, select their exact IDs from
`fdcare tape show`. This mode uses the existing ledger configuration and authenticates
the complete retained lane history, including each original manifest, payload and terms:

```bash
fdcare demand revisions --from tape:<earlier-entry-digest> --to tape:<later-entry-digest> --json
```

The selected captures must be adjacent releases with the same source basis and population
vintage. Ledger continuations also bind the closed anchor, tenant and world data digest.
Stale captures remain readable with degraded status; recapturing an old release does not
make its release history current. Missing, withdrawn and protected counts are never zero.

Pages retain the archive, world and original observation time; the next action preserves
the filters. Numeric comparisons use typed Derived claims with source provenance. Output
carries source manifests, editions, population vintages and rights digests, and explicitly
reports unavailable rate-reliability and world-support metadata. These are internal
comparisons of retained captures, with no claim of
live source freshness, witnessing, publication authority or inferred correction causes.
The world demand API also builds sparse reporting timelines and exact additions baselines
without filling missing snapshots or replacing protected cells with estimates.
`NativeWonderArchive` additionally replays the existing native WONDER capture bundle through
the same parser used by ingest. It preserves county/month rows and their original query,
edition, population exposure and source states, with authenticated native timelines,
revision comparisons and exact fitting. The configured archive profile selects the
corresponding aggregate or native CLI reader.

## Fitting revision-aware demand baselines

For programmatic demand modelling, the authenticated mortality archives provide
`fit_revision_baseline(&requests)`. It fits additions and removals separately at
explicit reporting lags, then returns an exact step trace for each cohort:
starting count, added count, removed count and projected count. For example, a
training revision from 12 to 11 implies a net-removal rate of 1/12; a younger
count of 24 projects to 22, with two modelled removals.

| Archive | Request type | Returned source-bound model |
|---|---|---|
| `DemandArchive` | `DemandSeriesRequest` | `ImportedRevisionBaseline` |
| `NativeWonderArchive` | `NativeSeriesRequest` | `NativeImportedRevisionBaseline` |
| `NativeStatCanArchive` | `NativeStatCanSeriesRequest` | `NativeStatCanImportedRevisionBaseline` |

Each result exposes `model()`, `inputs()`, `rights()` and `digest()`. Its identity
binds the fitted output to the selected authenticated timelines, retained
protection history, joined rights and native source admission. Missing lags stay
missing; incompatible supports or population exposures refuse; omitted protected
vintages still protect derived values. The existing `fit_chain_ladder` API supplies
the additions-only baseline for comparison.

These are deterministic, uncalibrated model estimates under an explicit assumption
that historical net-revision rates transfer to the target cohort. Source totals
identify net movements, so the model does not establish their gross causes or
supply predictive intervals. Model outputs retain the source rights and do not
authorize publication. See the [world contract](crates/fdcare-world/CONTRACT.md)
for the exact input bounds, refusal behavior and provenance guarantees.

## Reading original Canadian mortality captures

The same four demand commands can now read existing native StatCan 13-10-0768 captures.
Set `FDCARE_DEMAND_CONFIG` to the `fdcare.native-statcan-read/1` profile, pointing to the
existing ingest root, complete manifest set and independently pinned
`NativeStatCanArchive::replay_digest()`. The reader reopens the original weekly CSV,
WDS metadata, terms and retained source registry through their exact four-input lineage;
it does not need a converted aggregate export. The
[CLI contract](crates/fdcare-cli/CONTRACT.md#original-native-statcan-captures)
documents the configuration and bounds.

```bash
fdcare demand lanes --source 1.22 --json
fdcare demand vintage list --source 1.22 --json
fdcare demand show --geo Ontario --json
fdcare demand show --geo 2021A000235 --json
fdcare demand revisions --lane statcan-13-10-0768 --geo Ontario --json
```

Geography matches an exact publisher `GEO` or `DGUID`; each row retains its reference
week, age, sex, vector and coordinate. These native captures do not establish a
Residence/Occurrence basis, so `--basis` is refused for this profile. A population
vintage declaration is retained as provenance and supplies no rate denominator.
Release ordering uses WDS release time; recapturing an older release cannot make it
the latest release. `demand show --as-of` requires both the release and capture to
have existed by the requested UTC Unix-second cutoff. Freshness follows the source's
cube-end clock and strict 45-day boundary, independently of capture time.

Any confidential cell or program-protected recorded count from 1 through 9 protects
numeric output for the complete retained lane before filters or historical selection.
Original source states remain visible. An observed zero, a rounded-zero marker and an
unavailable cell remain distinct; a missing latest row cannot revive an earlier count.
Permitted counts and signed net revisions carry typed claims and original input pins.
A completed comparison with no changed source cells has an explicit `Unchanged` row
and both endpoint manifests, distinct from missing history or unmatched geography.

All configured inputs authenticate before selection. Complete pages include source
manifests and claims inside a sealed 32 KiB envelope, with continuations pinned to the
archive, world, tenant, query and observation time. The world API also exposes native
sparse capture timelines and adjacent revisions without filling missing snapshots.
These reads provide no source rates, calibrated forecasts or publication authority.

## Inspecting retained source status

`data status` discovers the seven supported source lanes in a provisioned ledger and
reports their latest authenticated captures, release age, source terms and rights:

```bash
fdcare data status --json
fdcare data status --source cdc-wonder-1.02 --json
fdcare data status --domain prices-labour --limit 2 --json
fdcare data status --domain Unknown --json
```

Use the existing world catalog, `FDCARE_STORE_ROOT`, `FDCARE_STORE_KEYS` and
`FDCARE_TENANT` settings described in
[the CLI contract](crates/fdcare-cli/CONTRACT.md#m0-authenticated-source-status-bd-059).
This read covers committed aggregate Tape captures. Files configured separately by
`FDCARE_DEMAND_CONFIG` do not become ledger captures merely by being present on disk.
Source filters use exact registered slugs; domain filters use the original V2 manifest.
Missing captures and legacy V1 manifests retain an unknown domain.

To inspect the releases behind a WONDER row, leave `FDCARE_DEMAND_CONFIG` unset
and follow the `demand vintage list` action for Residence or Occurrence. The
command keeps the same ledger snapshot and observation time. Each basis has
its own history. If the ledger changes, rerun `data status` for fresh links.
Domain-filtered views omit this action because the history spans releases.

The reader authenticates every retained capture, payload and terms document before
filtering or paging. Output distinguishes Missing, MonthlyBatchPending and Stale.
Release age uses the original availability clock and the stricter retained or registered
age limit, so recapturing an old release cannot refresh it. Pending captures become
Stale when their age limit expires. A source with changed terms receives a Conflicted
claim; this read does not readmit the terms.

Each complete page includes manifest digests, vintage and population-vintage metadata,
rights labels, typed extraction claims and next actions. Source observations, endpoint
URLs and raw terms remain unexposed. A missing, pending, stale or conflicted selection
returns degraded status with exit 4; an authenticated current selection exits 0. Current
describes the retained release's age, not live publisher completeness. Continuations
retain the complete anchor, world, tenant, filters and original observation time inside
sealed envelopes of at most 32 KiB.

## Inspecting retained data rights

`data rights show` explains the rights attached to an aggregate source capture committed
to the selected ledger. With the existing world, tenant and store configuration,
start with `fdcare tape status --json`. For sources with retained documents, follow
the `tape show` action to browse captures, then the `data rights show` action for
a displayed capture. To inspect another capture, use its exact `entry_id` as
`--artifact`. Metadata-only histories lack the documents required for this check.

```bash
fdcare data rights show --artifact "tape:<capture-entry-digest>" --json
fdcare data rights show --artifact "tape:<capture-entry-digest>" --sink public_release --json
```

The read authenticates the original manifest, source payload and terms against their
committed dependencies, then reports the actual label components, derived storage lane
and destination checks. It emits source identities and hashes without source observations
or raw terms. A historical or stale capture retains its original label and returns degraded
freshness. A newly hashed weakened label still fails source-policy validation.

If `data status` flags changed terms, follow its `data rights show` action to see
the affected destination checks. Different terms retained for the same source
give `ChangedForSource` and exit 4 even when the selected release is fresh. Use
`fdcare why 260` for the terms restriction. A destination with a stricter rule
can still report its own refusal, such as 259 for public release.

Destination results explain label checks for Raw and Derived encodings. They grant no
execution or publication authority; payload and release-view validation remain explicit
requirements. Aggregate captures leave lineage nodes and ODbL release bundles unavailable
when the retained evidence cannot establish them.

For the artifacts of a filed atlas, run `fdcare atlas gaps --json` and follow its
`data rights show` action, or name the manifest digest of the core, of a part of it, or
of an ODbL layer joined to it:

```bash
fdcare data rights show --artifact "atlas:<manifest-digest>" --json
fdcare data rights show --artifact "atlas:<manifest-digest>" --sink public_release --json
```

The answer names the sources the rows use, their joined rights and the recorded lineage
node with every input's role. An artifact whose node is missing or belongs to another one
is refused (266). An ODbL layer is a derivative database: its public release is refused
(267) until an ODbL release bundle exists, and none can be recorded at M0.

### Published figures of public operators

`fdcare public reproduce` adds up the totals SCI and Carriage print in their filings from the
cells they are made of. It reads one `FMT-ISSUER-MIRROR-1` file written by `fdcare-ingest
edgar-mirror`; set `FDCARE_ISSUER_MIRROR` to its absolute path and `FDCARE_ISSUER_MIRROR_DIGEST`
to its BLAKE3 digest.

```bash
fdcare public reproduce --issuer SCI --json
fdcare public reproduce --issuer SCI --kat 19 --json
fdcare public reproduce --issuer SCI --kat 33 --json
```

Without `--kat` it lists every identity the mirror carries for that operator. `--kat 19` holds
SCI's FY2025 report against its published amounts, with the two gaps nobody has explained kept
open. `--kat 33` shows comparable services on their own base years and never as one series. No
mirror of real filings is in this repository.

For native WONDER and StatCan archives, keep the same `FDCARE_DEMAND_CONFIG`,
world and tenant. Run `fdcare demand vintage list --json` and follow the
`data rights show` action for the first capture on a nonempty page. To inspect
another capture, use its full lowercase manifest digest in place of the placeholder.

```bash
fdcare data rights show --artifact "native:<manifest-digest>" --json
fdcare data rights show --artifact "native:<manifest-digest>" --sink public_release --json
```

This path authenticates the complete configured archive, including captures outside
the displayed page, and exposes the actual capture lineage with every original
input's role and digest. It needs no Tape store. WONDER selection uses the declared
source vintage within its basis; StatCan uses publisher release order and cube-end
freshness. Reacquiring an older release cannot make it current. Changed native terms
refuse before output. The result establishes the recorded capture lineage and label
checks; it does not certify a downstream ODbL release bundle or confer publication
authority. See the [CLI contract](crates/fdcare-cli/CONTRACT.md#native-archive-rights-and-capture-lineage)
for source clocks, refusal behavior, and output boundaries.

## Working with the plan

```bash
# Rebuild the plan of record from its parts (never edit the assembled file)
python3 -I planning/plan_parts/tools/assemble.py

# Check: numbering, line widths, freshness against the parts
python3 -I planning/plan_parts/tools/assemble.py --check --fresh

# Other checkers (each exits non-zero on a problem)
python3 -I planning/plan_parts/tools/p7_dag.py          # bead DAG: cycles, acceptance tests, widths
python3 -I planning/plan_parts/tools/p6_gate_arith.py   # quoted gate arithmetic
python3 -I planning/plan_parts/tools/refusal_catalog.py # refusal codes: collisions, families, exits
python3 -I planning/plan_parts/tools/phij_refresh.py --check   # generated appendix tables are fresh
python3 -I planning/plan_parts/tools/p7_schedule.py --scenario base   # working-day range per milestone
```

For OPEN deadlines, run `python3 -I planning/plan_parts/tools/p7_milestones.py --open-schedule`.
It checks the §38 tables against the registered identifiers and emits JSONL. Each dated obligation has a
milestone, role, timing, default and source location. Keep both stages of `OPEN-TIME-2` and `OPEN-TRUST-1`.
Rows marked `closed` or `never` have a null milestone. The owning sections govern the defaults. A schedule
entry supplies no evidence that a ruling was made or applied. BD-064 also requires the historical
`--family OPEN` query, which uses milestone mentions and can return a different set.

Edit a part under `planning/plan_parts/`, re-assemble, then run the checks. Owner rulings live in plan §0.3a
(ODR-01…ODR-11).

## Working with the beads

The task graph is in [beads_rust](https://github.com/Dicklesworthstone/beads_rust) (`br`). The SQLite database is
local; `.beads/issues.jsonl` is the tracked export.

```bash
br sync --import-only        # after cloning: build the local DB from issues.jsonl
br ready --json              # unblocked work
br stats --json              # current counts, including follow-up work
bv --robot-next              # graph-aware top pick (never run bare `bv`)
br show <id> --json          # a bead is self-contained: deliverable, tests, gates, why
br dep cycles                # must stay empty
br sync --flush-only         # before committing bead changes
```

The original 417 issues comprise a program epic, five milestone epics (M0–M4), 324 plan beads (`BD-001`…`BD-324`), a
shared end-to-end harness and 86 work-package × milestone end-to-end beads. Every plan bead carries its acceptance
checklist, with unit tests and JSONL-logged e2e scripts. Follow-up issues track gaps in implementation and evidence.

## Licence

[MIT License with the OpenAI/Anthropic Rider](LICENSE), the same licence as FrankenSim and the rest of the franken
suite. Copyright (c) 2026 Jeffrey Emanuel. Any distribution of this work or a derivative must include the rider
unmodified.
