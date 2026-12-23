/** One vocabulary for chapter openers, link previews and search. A result
 * can go straight to the middle of the page, past all the introductions. */
import type { Entry } from "./figures/_find";

export const headline = "A funeral company *you can rehearse*.";
export const overview = "Try a scripted Sim shift, model US access or replay historical reports in this tab. A full US and Canadian company run by autonomous agents is a research goal.";

export const chaptersByScope: Record<string, string> = {
  home: "Local simulation",
  twin: "US model and static studies",
  company: "Sim practice",
  boundary: "Sim and code examples",
  custody: "Sim exercises",
  evidence: "Historical replay and examples",
  money: "Sim calculations",
  atlas: "US scenarios",
  agents: "Sim terminal and reference",
  inside: "Source and replay",
};

/** Match the mechanism used by the mounted figure. The worker is shared by
 * just three views. A separate WASM calculator has no access to that disk. */
const practice = "Shared Sim company";
const study = "Precomputed study";
const calculator = "Separate Sim calculation";
const reference = "Registry reference";
const mechanical = "Mechanical simulation";
export const scopes: Record<string, string> = {
  shift: practice, audit: practice, terminal: practice,
  lab: "US tract model", reach: study, swing: study,
  day: calculator, trade: calculator, desk: calculator, schedules: calculator,
  county: calculator, trust: calculator, preneed: calculator, wait: calculator,
  hoist: mechanical, lift: mechanical, lowering: mechanical,
  verbs: reference, acts: reference, refusals: reference, locks: reference, firewall: reference,
  forge: "Compiler examples", nowcast: "Historical replay",
  hidden: "Synthetic example", phrases: "Local text check", cooler: "Temperature example",
};

const sections: Record<string, string> = {
  journey: "reach", counts: "schedules", florida: "trust", waiting: "wait",
  words: "phrases", commands: "verbs",
};

export function scopeAt(id: string): string {
  const label = scopes[sections[id] ?? id] ?? chaptersByScope[id];
  if (typeof label !== "string") throw Error(`No scope for ${id}`);
  return label;
}

export function searchEntry(row: Entry): Entry {
  const to = row[4].slice(1);
  const scope = ["scales", "nation", "proof", "code", "family"].includes(to)
    ? "Static overview"
    : scopeAt(to);
  const result: Entry = [...row];
  result[2] = `${scope} · ${row[2]}`;
  return result;
}
