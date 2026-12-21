/**
 * The three custody schedules of plan §15.2, ported from `build_s0_s1_s2_schedules` in
 * crates/fdcare-world/src/registers.rs, with the count-only control and the per-person checks.
 */
export type ScheduleId = "S0" | "S1" | "S2";
export interface Stay {
  unit: 1 | 2 | 3 | 4;
  /** Hours from the start of day one. */
  intake: number;
  /** When the person reaches refrigeration; the intake hour if they arrived there. */
  cold: number;
  identity: number;
  release: number;
  /** The tag issued at intake, and the tag presented at release. */
  tag: string;
  releasedAs: string;
}
export const HOLDING_LIMIT_HOURS = 24;

const base: Stay[] = [
  { unit: 1, intake: 1, cold: 1, identity: 37, release: 38, tag: "A", releasedAs: "A" },
  { unit: 2, intake: 2, cold: 2, identity: 39, release: 40, tag: "B", releasedAs: "B" },
  { unit: 3, intake: 18, cold: 36, identity: 52, release: 53, tag: "C", releasedAs: "C" },
  { unit: 4, intake: 26, cold: 26, identity: 54, release: 55, tag: "D", releasedAs: "D" },
];
export const schedules: Record<ScheduleId, Stay[]> = {
  S0: base,
  S1: base.map((s) => (s.unit === 3 ? { ...s, intake: 6 } : s)),
  S2: base.map((s) => (s.unit === 1 ? { ...s, releasedAs: "B" } : s.unit === 2 ? { ...s, releasedAs: "A" } : s)),
};

export type Daily = [intake: number, released: number, inCare: number, refrigerated: number];
/** What a count-only control sees at the end of each day. */
export function daily(stays: Stay[]): Daily[] {
  return [0, 1, 2].map((d) => {
    const from = d * 24;
    const to = from + 24;
    const inside = (h: number) => h >= from && h < to;
    const held = stays.filter((s) => s.intake < to && s.release >= to);
    return [
      stays.filter((s) => inside(s.intake)).length,
      stays.filter((s) => inside(s.release)).length,
      held.length,
      held.filter((s) => s.cold < to).length,
    ];
  });
}

export interface Finding {
  unit: number;
  code: 121 | 122;
  hours?: number;
}
/** What the per-person checks find. */
export function findings(stays: Stay[]): Finding[] {
  return stays.flatMap((s): Finding[] => {
    const out: Finding[] = [];
    const warm = s.cold - s.intake;
    if (warm > HOLDING_LIMIT_HOURS) out.push({ unit: s.unit, code: 122, hours: warm });
    if (s.tag !== s.releasedAs) out.push({ unit: s.unit, code: 121 });
    return out;
  });
}
