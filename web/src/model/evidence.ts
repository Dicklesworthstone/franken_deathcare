/** Evidence classes and their meet (crates/fdcare-claim/src/lift/epistemic.rs), and counts that may be hidden (crates/fdcare-core/src/count.rs). */
export const classes = [
  ["Measured", 5, "A checked measurement with a known error"],
  ["Derived", 4, "Computed from other claims"],
  ["ModelledCalibrated", 3, "A model whose forecasts have been scored"],
  ["ModelledUncalibrated", 2, "A model with no track record"],
  ["Elicited", 2, "Structured expert judgment"],
  ["Transferred", 2, "Carried over from a similar place"],
  ["Assumed", 1, "Stated without support"],
  ["Assertion", 0, "Someone said so, including an agent"],
] as const;
export type Class = (typeof classes)[number][0];
export const rank = (c: Class) => classes.find(([n]) => n === c)![1];
/** The strongest class both inputs can support. Two different classes at rank 2 have only `Assumed` below both. */
export function meet(a: Class, b: Class): Class {
  if (a === b) return a;
  if (rank(a) < rank(b)) return a;
  if (rank(b) < rank(a)) return b;
  return "Assumed";
}

export type Cell = { kind: "observed"; n: number } | { kind: "suppressed" } | { kind: "missing" };
export type Total = { kind: "range"; lo: number; hi: number } | { kind: "missing" };
/** CDC WONDER hides small counts; the project holds every hidden cell as the range 0 to 9. */
export const HIDDEN: [number, number] = [0, 9];
export function total(cells: Cell[]): Total {
  let lo = 0;
  let hi = 0;
  for (const c of cells) {
    if (c.kind === "missing") return { kind: "missing" };
    lo += c.kind === "observed" ? c.n : HIDDEN[0];
    hi += c.kind === "observed" ? c.n : HIDDEN[1];
  }
  return { kind: "range", lo, hi };
}

export interface NoClaim {
  phrase: string;
  permitted: string;
}
export interface Hit {
  from: number;
  to: number;
  word: NoClaim;
}
/** Finds the registry's phrases in a sentence: whole words, longest first, no overlaps. */
export function flagged(text: string, words: NoClaim[]): Hit[] {
  const hits: Hit[] = [];
  for (const word of [...words].sort((a, b) => b.phrase.length - a.phrase.length)) {
    const source = word.phrase.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/\s+/g, "\\s+");
    for (const m of text.matchAll(new RegExp(`(?<![\\w-])${source}(?![\\w-])`, "gi"))) {
      const from = m.index;
      const to = from + m[0].length;
      if (!hits.some((h) => from < h.to && to > h.from)) hits.push({ from, to, word });
    }
  }
  return hits.sort((a, b) => a.from - b.from);
}
