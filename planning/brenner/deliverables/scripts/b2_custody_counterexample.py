#!/usr/bin/env python3
"""X-B2-2: aggregate state cannot evaluate custody requirements (pass B2, pane cc_2).

Builds three synthetic one-location schedules (no real persons; ids are opaque
tokens) whose DAILY AGGREGATES are identical: intakes, dispositions, end-of-day
occupancy and refrigerated-slot use. Then evaluates, per case:

  R1  Florida s.497.386 pattern (E265): no hold beyond 24 h unless refrigerated
      (<= 40 F) or embalmed. Evaluated as: unrefrigerated, unembalmed elapsed time
      since receipt must be <= 24 h.
  R2  identity integrity: the decedent released to the retort must be the one
      whose authorization was signed (dual-ID record matches).
  R3  count conservation per day: occ(t) = occ(t-1) + intakes - dispositions.

Schedule S0 satisfies R1-R3. S1 differs only in WHICH case waited unrefrigerated
(one case 30 h). S2 swaps two identity tokens at disposition. R3 (the only check an
aggregate state can run) passes for all three; R1 fails for S1; R2 fails for S2.
Deterministic. Run with `python3 -I`.
"""

H = 1  # one hour

# Each case: (case_id, token, t_receipt_h, t_refrigerated_h or None, t_disposed_h,
#             token_at_disposition, authorized_token)
S0 = [
    ("C1", "T1", 2, 3, 40, "T1", "T1"),
    ("C2", "T2", 5, 6, 44, "T2", "T2"),
    ("C3", "T3", 20, 30, 60, "T3", "T3"),   # 10 h unrefrigerated, spans the day-0 boundary
    ("C4", "T4", 30, 31, 70, "T4", "T4"),
]
# S1: identical receipt and disposal times; C3 is refrigerated at once and C2 instead
# waits 30 h unrefrigerated. End-of-day refrigerated counts are unchanged.
S1 = [
    ("C1", "T1", 2, 3, 40, "T1", "T1"),
    ("C2", "T2", 5, 35, 44, "T2", "T2"),   # 30 h unrefrigerated -> breach
    ("C3", "T3", 20, 21, 60, "T3", "T3"),
    ("C4", "T4", 30, 31, 70, "T4", "T4"),
]
# S2: same times as S0, but C1 and C2 tokens are swapped at disposition.
S2 = [
    ("C1", "T1", 2, 3, 40, "T2", "T1"),
    ("C2", "T2", 5, 6, 44, "T1", "T2"),
    ("C3", "T3", 20, 30, 60, "T3", "T3"),
    ("C4", "T4", 30, 31, 70, "T4", "T4"),
]


def daily_aggregates(s, days=3):
    out = []
    for d in range(days):
        lo, hi = 24 * d, 24 * (d + 1)
        intake = sum(1 for c in s if lo <= c[2] < hi)
        disp = sum(1 for c in s if lo <= c[4] < hi)
        occ = sum(1 for c in s if c[2] < hi <= c[4])
        refr = sum(1 for c in s if c[3] is not None and c[3] < hi <= c[4])
        out.append((intake, disp, occ, refr))
    return out


def r1_breaches(s, limit_h=24):
    return [c[0] for c in s if (c[3] if c[3] is not None else c[4]) - c[2] > limit_h]


def r2_breaches(s):
    return [c[0] for c in s if c[5] != c[6]]


def r3_ok(s, days=3):
    agg = daily_aggregates(s, days)
    prev = 0
    for intake, disp, occ, _ in agg:
        if occ != prev + intake - disp:
            return False
        prev = occ
    return True


for name, s in (("S0", S0), ("S1", S1), ("S2", S2)):
    print(f"{name} daily (intake, disposed, occupancy, refrigerated) = {daily_aggregates(s)}")
    print(f"   R3 count conservation: {'PASS' if r3_ok(s) else 'FAIL'}; "
          f"R1 24 h breaches: {r1_breaches(s) or 'none'}; R2 identity breaches: {r2_breaches(s) or 'none'}")

same = daily_aggregates(S0) == daily_aggregates(S1) == daily_aggregates(S2)
print(f"\nAll three schedules have identical daily aggregates: {same}")
print("Conclusion: an aggregate (count) state passes R3 in all three and cannot see R1 or R2;")
print("per-case timing and identity-token binding are required state for any location-scale world.")
