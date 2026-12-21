/**
 * The four people in the project's own three-day custody test (`build_s0_s1_s2_schedules` in
 * crates/fdcare-world/src/registers.rs), as the page draws them. The checks run in the engine.
 */
export interface Stay {
  unit: 1 | 2 | 3 | 4;
  /** Hours from the start of day one. */
  intake: number;
  /** When the person reaches refrigeration; the intake hour if they arrived there. */
  cold: number;
  release: number;
  /** The tag issued at intake, and the tag presented at release. */
  tag: string;
  releasedAs: string;
}
const base: Stay[] = [
  { unit: 1, intake: 1, cold: 1, release: 38, tag: "A", releasedAs: "A" },
  { unit: 2, intake: 2, cold: 2, release: 40, tag: "B", releasedAs: "B" },
  { unit: 3, intake: 18, cold: 36, release: 53, tag: "C", releasedAs: "C" },
  { unit: 4, intake: 26, cold: 26, release: 55, tag: "D", releasedAs: "D" },
];
/** `ambient` is how many hours the third person waits outside the cooler. `swap` exchanges two wristbands. */
export const stays = (ambient: number, swap: boolean): Stay[] =>
  base.map((s) => {
    if (s.unit === 3) return { ...s, intake: s.cold - ambient };
    if (swap && s.unit < 3) return { ...s, releasedAs: s.tag === "A" ? "B" : "A" };
    return s;
  });
