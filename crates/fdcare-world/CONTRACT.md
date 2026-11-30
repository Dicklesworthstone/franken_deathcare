# CONTRACT — `fdcare-world`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Core deathcare world model holding append-only domain registers (custody, case, site/resource,
  space/right, contract, trust, market), event kernel, deterministic projections, discrepancy stock, atlas reader,
  operations and reservation register (A′), consumer-speech utterance kernel, and boundary modules slated for
  mechanical M2 splits (plan §13–§23, §30.4).
- **Layer:** `K` (rank 2; plan §30.5). Depends only on `fdcare-core` (S0), `fdcare-claim` (K rank 0), and
  `fdcare-law` (K rank 1); Cx-free and `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; populated across M0–M1; mechanical splits at M2).

## Owns and Does Not Own

- **Owns:** `registers`, `custody`, `space` (incl. `estate`), `contract`, `trust` (incl. `care`), `market`,
  `atlas` (reader), `demand` (splits at M2), `ops`, `service`, `settle`, `decide` (splits at M2),
  `cards` (incl. `cards::physics`; splits at M2), `authz` (splits at M2), `effects` (splits at M2), `utter`.
- **Does not own:** S0 spine (`fdcare-core`), claim algebra (`fdcare-claim`), law editions (`fdcare-law`), gym scoring
  and baselines (`fdcare-gym`), sealed truth or HumanActModel (`fdcare-sealer`), durable ledger storage
  (`fdcare-ledger`), async runtime/I/O (`fdcare-runtime`), or external airlock subprocesses (`fdcare-bridge`).

## Public Types and Formats with Versions and Determinism Class

- **Shell state (BD-002):** Empty crate shell only; no domain logic yet.
- **Planned public types & formats:** Append-only register events and projections (§13–§23), `Discrepancy`,
  `ConsumerDelivery` (`FMT-UTTER-1`), `CardPin` (`FMT-CARDPIN-1`), surface readers (`FMT-SURF-1`), `DecisionCard`,
  effect FSM types.
- **Determinism class:** `BitwisePortable` pure kernel transitions driven strictly by `(inputs, KernelCtl)` (INV-P5).

## Invariants and Guards

- **INV-P5 / INV-CX-2:** Cx-free pure kernel; zero I/O, zero ambient clock, zero `asupersync` dependency.
- **INV-P8:** Reserved human acts are unrepresentable as agent actions.
- **INV-P9 / ADJ-10:** Every consumer-facing byte comes exclusively from `utter` template + typed-slot rendering over
  a published GPL; no per-family price discrimination, grief targeting, or voice cloning.
- **ODR-03:** Custody-harm margin is 0.
- **INV-SCOPE-2 (§30.5):** Boundary modules `authz`, `effects`, and `utter` import only S0, `fdcare-claim`,
  `fdcare-law`, and each other's public types, never sibling world modules; `utter::seal` call sites are restricted.
- **KILL-ATLAS-1:** Never impute unknown national-atlas numbers (`FDCARE-REF-700`).

## Refusals with Exit and Fix

- `FDCARE-REF-120` (`CustodyConservation`, exit 3): custody conservation residual detected; fix:
  `fdcare custody trace --site S --day D`.
- `FDCARE-REF-301` (`Cross-tenant data`, exit 7): cross-tenant boundary violated; fix: `fdcare coi check <effect>`.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): agent attempted reserved human act; fix:
  `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-469` (`FreeTextToConsumerChannel`, exit 7): non-template free text aimed at consumer channel; fix:
  `fdcare utter draft --template …`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): forbidden upward or cross-boundary import; fix: `move the type down`.
- `FDCARE-REF-700` (`UnknownAttributeNoNumber`, exit 3): numeric query on unknown atlas attribute; fix:
  `fdcare atlas gaps --attr <a>`.

## No-Claims

- Never asserts regulatory compliance, identity verification, custody attestation, disposition authorization, remains
  release, trust funding, care-fund adequacy, consumer disclosure, legal requirement, inventory saleability, financial
  statement, or execution authorization (§S12). Physics cards/surfaces carry `NoRegulatoryCertification` (ADR-FSIM-06).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None at BD-002 (later `FD-FSCI-00` only if admitted on named modules; never FrankenSim or FA deps).
- **Data / Pattern rows (later milestones):** `FD-FSIM-DATA` (Data posture for `cards::physics` at M1); `A-02`
  (Pattern analogue for `decide`).

## Verbs and Gates

- **Verbs:** None directly (library crate; exposed via `fdcare-cli`).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-ATLAS-00`, `GATE-DEMAND-00`,
  `GATE-CUSTODY-00`, `GATE-OPS-01`, `GATE-PRICE-01`, `GATE-UTTER-01`.

## Split or Retirement Condition

- **Mechanical M2 splits (§30.4, §30.6):** At M2 unlock, modules `demand`, `decide`, `cards` (incl. `cards::physics`),
  `authz`, and `effects` split mechanically into `fdcare-demand`, `fdcare-decide`, `fdcare-cards`, `fdcare-authz`,
  and `fdcare-effects` (OPEN-SCOPE-1 governs any earlier split only by owner ratification at M1).
