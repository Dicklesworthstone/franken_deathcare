# FrankenDeathcare program

| Quantity | Value | Anchor |
|---|---|---|
| US deaths | 3,072,666 (2024 final); 3,094,593 (2025 provisional) | E237 |
| Canadian deaths | 326,779 (2024) | E326 |
| Cremation rate | US 62.8%, Canada 77.4% (CANA 2025, provisional); NFDA projects 82.3% US by 2045 | E238 |
| US funeral-home establishments | 15,183 (CBP 2023, NAICS 812210); NFDA claims 15,401 | E335, E237 |
| US cemetery and crematory establishments | 5,049 (CBP 2023, NAICS 812220; 2,129 nonprofit) | E335 |
| Mapped US cemetery points | 187,289 (USGS NSD; no owner, status or size) | E330 |
| SCI footprint (YE2025) | 1,485 funeral service locations, 500 cemeteries, 312 combinations; ~36,000 cemetery acres | E200, E201 |
| SCI revenue (2025) | $4,309.2M (funeral $2,405.5M, cemetery $1,903.7M) | E207 |
| SCI preneed backlog (2025) | $17.01B at fair value (trust 8.28, insurance 8.73) = 3.95× revenue | E217, E218 |
| Preneed maturity | "on average is ~10 years from time of sale" (SCI) | E205 |
| Carriage footprint (2025) | 155 funeral homes, 28 cemeteries; $417.4M revenue | E233 |
| Cases per location a year | SCI ≈ 187, Carriage ≈ 268, national ≈ 202 | E374 |
| Press-reaching custody or storage scandals | ≈ 1.5–4 × 10⁻⁴ per provider-year (Return to Nature, Tri-State, Menorah, Eden, others) | E293–E305 |

Deathcare is asset-intensive (cemetery land sold before it is developed, retorts, coolers, hearses, chapels),
operationally intensive (24-hour first calls, legal holding clocks, scarce licensed staff) and obligation-heavy
(preneed contracts maturing a decade out; perpetual care that never ends). Its value lives in local density —
SCI's own list of "local scale" levers is shared services, funeral directors and sales counselors, transportation,
centralized care centres and collective marketing (E230) — and in long-dated money.

## Hard rules every bead inherits

- Reserved acts (custody acceptance, identity verification, authorizing-agent consent, release to retort or grave, release of cremated remains, trust money movement, price-list publication, legally required consumer disclosures) are unrepresentable as agent actions; HumanActs are minted only by fdcare-authd (Shadow/Real) or the sealer's HumanActModel (Sim). Never add an agent path that performs one (ADR-PROG-01, INV-P8).
- Consumer-facing bytes come only from the template/price kernel; LLM text goes to staff only (ADR-PROG-05, ADJ-10). No per-family price discrimination, no grief targeting, no voice cloning.
- Real deployment is closed in this plan (INV-P3, ODR-02): Sim and Shadow only. Sim/Replay/Shadow receipts never satisfy a Real release guard.
- Custody-harm margin is 0 (ODR-03): a promotion may not raise any custody-harm channel's hazard.
- Rider-licensed suite code (asupersync, franken_accounting, FrankenSim, fsqlite, fastmcp, frankenscipy, franken_mining) is not built, run or tested by agents until the licensor's permission record exists (OPEN-LIC-1a, BD-001; refusal 521). Agents may draft.
- ≤ 12 main crates through M1; a crate, verb, bin or capability is usable only when its allowlist row, gate record and owner-ratified exit record admit it (GATE-SCOPE-01; readiness is not admission).
- Never delete files or run destructive git/filesystem commands; cargo builds go through the rch offload; big scratch on $BUILD_SSD, never /tmp.

## Definition of Implemented (§0.4)

A capability is **Implemented** only when all seven hold: (1) code merged; (2) its CONTRACT.md states inputs,
outputs, invariants, refusals and no-claims; (3) unit tests and at least one known-answer or oracle test; (4) its
gate record exists with arithmetic and the command that produced it; (5) it is reachable from a registered verb (or
is a library used by one); (6) its claims carry evidence class and provenance; (7) a fresh agent can use it from
`fdcare robot-docs` alone. Anything less is "exists", "scaffolded" or "planned" — say which. A status report that
calls something done without all seven is a defect (franken_mining's open-M0 lesson, §6).

---
## Design


## Acceptance

