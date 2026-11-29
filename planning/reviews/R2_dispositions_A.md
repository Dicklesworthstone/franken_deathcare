# R2 dispositions: integrator A (R2-agy-01…07, 15, 17, 19)

Counts: 10 changes; 2 accepted, 8 modified, 0 rejected. No refusal row changed (474, 545, 618, 348 and 234 are
reused), so `phij_refresh.py` was not needed. New register IDs: FMT-ENV-1, INV-ENV-3 (§11.4–§11.5), FMT-SEALER-1
(§26.4), FMT-MCPCALL-1 (§28.9), INV-PRICE-11 (§17.5); `ALIAS FMT-SNAP-1 → FMT-VINTAGE-1` (§12.4). No crate added
(≤ 12 main crates held; modules moved, not crates).

| change | accept/modify/reject | reason | canonical home / where applied |
|---|---|---|---|
| R2-agy-01 kernel layering | modify | Verified: S0 `fdcare-core` (std only) cannot hold `utter`/`authz`/`effects`, which need `Claim<Money>`, ledger refs and world types (a back-edge into K); `fdcare-claim`→`HumanActRef` and `fdcare-law`→`HumanId` also pointed up. Instead of a new crate, the three modules move to `fdcare-world` (no other world-module edges, so the M2 split stays a move), and the shared vocabulary drops to S0: `fdcare-core::acts` and `fdcare-core::count`. The ingest closure links only `fdcare-core`. | §12.4 (`fdcare-core::acts`), §9.1/§9.4 (`count`, SubjectId), §12.1; §17.1/§17.4 (`fdcare-world::utter`); §27.1 homes; §30.5 S0 row and no-back-edge paragraph; §30.4 owner; INV-SUB-1 |
| R2-agy-02 escape hatches | modify | Verified all three. J.7 now states that rows 4 (U2 absent, 462; legal text only as a row-11 `PublishedDocRef`, 474) and 33 (row 22, ADR-FA-06) are not agent-executable. Row 22 is staged by holder class, with `holder_class` on the manifest; manifests are built per (book, month, family group, holder class). Templates are approved through the existing row 11 on the entry digest (474 reused; no new act or code). H.1 lists the protected firewall/authority/speech registries under CODEOWNERS plus `xtask check-registry-owners`; the reviewer's refusal 524 belongs to the allowlist, so it is not reused. | App J.7, J.2 rows 19/22 and bullets, J.8 (two PostingApproved stage rows), H.1, H.4 key rule, H.19; §27.7 table and paragraph; §33.6 `HolderClass`; ADR-FA-06; §25 holder text |
| R2-agy-03 trust money | modify | Verified: escheat had no row and `Money` amounts could flip direction. Adopted `PositiveMoney` (§8.4), a sealed `TrustEvent(TrustEventKind)`, a deposit carrying its kernel digest, `FlowSource` on income and fees, `Escheat` under `TrustWithdrawal{reason}` (row 19, so no 29th act), an R1 class entry for kernel-bound Sim deposit initiation, and a countersign stated per jurisdiction row (seed: none) in place of "dual". | §8.4; §20.3–§20.5, §20.7; §27.6 R1 row and paragraph; §27.7 row; J.2 row 19; Part I agent row |
| R2-agy-04 consumer delivery | modify | Verified. `PublishedDocRef` gains scope, jurisdiction, locale, editions, effective-from and supersedes, and `render()` checks it is in force (INV-PRICE-11, 474). `StatementLine` is defined; `ItemizedStatement` is sealed, built only by `itemize()`, and delivered as `Slot::Statement` through the one `render()`, so no second render function exists. `DeliveryScope` gains `location`. MCP calls reach `fdcared`'s socket (M2) in FMT-MCPCALL-1; `fdcared` computes G-MCP-SCOPE; no token: 545. | §17.4–§17.5, H.19; §28.9, ADR-SUB-04, §30.5 U row, INV-SUB-1 |
| R2-agy-05 sealer protocol | modify | Verified the four-call cap against the episode, human-act, canary and campaign users. FMT-SEALER-1 has a 0660 client socket (four confirmation calls plus Episode, HumanAct, CanaryScan and Health) and a 0600 admin socket (CampaignOpen/Close). Changed from the review: the body uses the §12.4 `Frame` with `FDCR` magic and a hand-written codec, not canonical JSON (sealer std-only; ADR-LEDGER-03). The canary is scanned by CAS digest, not raw text. Health sits on the client socket. Peer uid comes through one audited FFI call. | §26.4 (FMT-SEALER-1), ADR-GYM-03, G-SEAL; §12.6; §29.6 sealer sentence |
| R2-agy-06 split types | modify | Verified every split. A single `DecisionCard` in §23.4 with `AlternativeBody::{Ops, Capital, Proposal}` replaces the proposed `OpsDecisionCard`/`CapitalDecisionCard` pair, so there is one type (ADR-CAP-01). KernelCtl is defined in §12.4 and §29.6 cites it. `SubjectId` (16 kinds covering all 28 rows) is defined in §9.4, and J.2 gains a Subject column. SpaceId is defined in §9.4. Ghost types are replaced (`TimeInterval`/`HalfOpen` → `Interval<DcInstant>`, `CivilInstant`, `NaiveDate`, `Blake3Digest`, `[u8;32]`, `ExactMoney` → `Money`). `CustodyLegRef` → `CustodyLegId`. | §8.5, §9.4, §12.4, §15.4, §16.4, §18.4, §21, §23.4, §26.4, §27.4, §29.6, §32.4; J.2, J.4, H.4 |
| R2-agy-07 envelope schema | modify | Verified the four-way conflict. FMT-ENV-1 is defined once in §11.4 (version `"1.0"`, an exact ordered key list, payloads under `data`, merged `epistemic`, `holds` with `predicate`, typed `deadlines`, `page`, typed `CommandTemplate`) plus INV-ENV-3. The key name `command` is kept but typed. Custody moves to `data.custody`. `InCustody` (the real state) replaces `InCare`. | §11.4–§11.5; §15.7, §17.7, §28.3, §28.6, §32.8 instances |
| R2-agy-15 snapshot, serde, cells | accept | Verified: FMT-SNAP-1 dropped the lane and terms fields, and "serde only in the envelope" contradicted FMT-CROSS-1 and the TOML registries. FMT-SNAP-1 is retired into FMT-VINTAGE-1, which gains `fetched`. serde is confined to text boundaries. CELL-RESV and CELL-FA-OUTBOX are added. | §12.3, §12.4, §32.4; A.4 alias row; A.3 row |
| R2-agy-17 ingest dispatch | modify | Verified: main cannot link `fdcare-ingest`. `fdcare-ingest` becomes an M0 bin and an airlock row (digest 514; fail-closed to Stale 234). Changed from the review: it is an in-repo binary built at the same commit, so it gets an xtask-recorded digest, not an FD-* stack row. | §29.7 airlock table, INV-SUB-1, §30.6 bins, H.17, §32.8 |
| R2-agy-19 batch exit order | accept | Verified: 7 > 8 hid integrity failures. The order is now 9 > 8 > 7 > 5 > 6 > 3 > 2 > 4 > 0, and lists take `--limit` (50, max 1,000) and `--cursor` and fill `page`. | §28.7; §11.4 `page` |

## FOR OTHER PARTS

- **Spine §S9 (lead).**
  - `fdcare-core` modules become `ids`, `units`, `money`, `time`, `count`, `acts`, `refusal`, `kernelctl`, `registry`, `lift`; its Owns text drops "effect FSM, utterance kernel types" and adds "act vocabulary, count cell".
  - `fdcare-world` adds `authz` (→ `fdcare-authz` M2), `effects` (→ `fdcare-effects` M2) and `utter`.
  - The sealer row's "4 socket calls" becomes "FMT-SEALER-1 client and admin sockets".
  - The `fdcare-mcp` row adds "behind `fdcared`'s socket (FMT-MCPCALL-1)".
- **Part VII (lead).**
  - Line 100 (§39.2): `fdcare-core::{authz, effects, lift}` becomes `fdcare-core::{acts, count, lift}` plus `fdcare-world::{authz, effects, utter}`.
  - Line 453: add `count` and `acts` to the S0 modules.
  - Line 497 (WP-11): `fdcare-world::{effects, authz}` plus `fdcare-core::acts`.
  - Line 505 (WP-12), and lines 682 and 986 (BD-010): "four/4 socket calls" becomes "FMT-SEALER-1: framing, client 0660 and admin 0600 sockets, SO_PEERCRED/getpeereid".
  - Line 534 (WP-16): `fdcare-world::utter`.
  - Line 749 (BD-067): `unit:fdcare-world::effects`.
  - BD-009/BD-059 and the §39.2 bins: add the `fdcare-ingest` bin (M0) and the ingest airlock (§29.7).
  - The M2 MCP beads depend on `fdcared` (FMT-MCPCALL-1).
- **Part VI / integrator B (gates).**
  - GATE-ENV-DC-01 should validate against §11.4's key list (INV-ENV-3).
  - GATE-SEAL-01's attack set should include same-uid, wrong-socket, oversize and bad-CRC FMT-SEALER-1 calls.
  - GATE-PRICE-01 probes should include an out-of-force `PublishedDocRef` and an unapproved catalogue entry (474).
- **Integrator B (verbs and handles).**
  - §9.4 `SubjectId` is the type for R2-agy-14's `Handle::Subject`.
  - FMT-ENV-1 `page` exists for R2-agy-16 and 19.
  - The §28.9 bullet now names FMT-MCPCALL-1.
- **Tool drift, not caused by A.**
  - `alias_map.py --check` now flags KA-DC-2/3 as ACTIVE, because P6 §34.5 registers them (rows absent in the baseline). A.4's "0 flagged" comment needs the owner's decision.
  - P4's "Length: body 1535 lines" register note is stale after both integrators' edits.
