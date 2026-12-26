import { $ } from "./lib";

/** The county file the build writes: Census estimates, with each county's place on an Albers map one unit wide. */
export interface Counties {
  /** Height of the map for a width of 1. */
  height: number;
  names: string[];
  states: string[];
  x: number[];
  y: number[];
  pop: number[];
  /** Resident deaths, five values per county: years to June 30, 2021 through 2025. */
  deaths: number[];
  seasons: Seasons;
}
/** How far each state's deaths swing over a year, and the day of the year they peak. From CDC's weekly counts. */
export type Seasons = Record<string, [swing: number, peak: number]>;
export const latest = (c: Counties, i: number) => c.deaths[i * 5 + 4]!;
let request: Promise<Counties> | undefined;
export const counties = () =>
  (request ??= fetch(COUNTIES_URL).then((r) => {
    if (!r.ok) throw Error(`The county file returned ${r.status}`);
    return r.json() as Promise<Counties>;
  }));

/** Keep the state separate. "CO" occurs in every "County", and a large
 * namesake must never displace an exact match from the seven choices. */
export function countySearch(data: Pick<Counties, "names" | "states">, order: readonly number[]) {
  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/[.,\s]+/g, " ").trim();
  const names = data.names.map(fold);
  const states = data.states.map(fold);
  const codes = new Set(states);
  return (text: string) => {
    const comma = text.lastIndexOf(",");
    const words = fold(comma < 0 ? text : text.slice(0, comma)).split(" ").filter(Boolean);
    let state = comma < 0 ? "" : fold(text.slice(comma + 1));
    if (comma < 0 && words.length && codes.has(words.at(-1)!)) state = words.pop()!;
    if (!state && !words.length) return [];
    const name = words.join(" ");
    const exact: number[] = [], prefix: number[] = [], other: number[] = [];
    for (const i of order) {
      if (state && !states[i]!.startsWith(state)) continue;
      const key = names[i]!;
      if (!words.every((word) => key.includes(word))) continue;
      if (key === name) exact.push(i);
      else if (key.startsWith(words[0] ?? "")) prefix.push(i);
      else other.push(i);
    }
    return [...exact, ...prefix, ...other].slice(0, 7);
  };
}

/** A query is provisional until a choice is made. Leaving the field or
 * pressing Escape puts the name that belongs to the displayed result back. */
export function countyPicker(root: HTMLElement, data: Counties, choose: (i: number) => void) {
  const input = $<HTMLInputElement>(root, "input[role=combobox]");
  const list = $(root, "[role=listbox]");
  const label = data.names.map((name, i) => `${name}, ${data.states[i]}`);
  const rank = label.map((_, i) => i).sort((a, b) => latest(data, b) - latest(data, a));
  const find = countySearch(data, rank);
  let selected = "";
  let matches: number[] = [];
  let active = 0;
  const id = (k: number) => `${list.id}-${k}`;
  const paint = () => {
    list.replaceChildren(...matches.map((i, k) => {
      const item = document.createElement("li");
      item.id = id(k);
      item.dataset.i = String(i);
      item.setAttribute("role", "option");
      item.setAttribute("aria-selected", String(k === active));
      item.textContent = label[i]!;
      return item;
    }));
    list.hidden = !matches.length;
    input.setAttribute("aria-expanded", String(!!matches.length));
    if (matches.length) input.setAttribute("aria-activedescendant", id(active));
    else input.removeAttribute("aria-activedescendant");
  };
  const cancel = () => {
    input.value = selected;
    matches = [];
    paint();
  };
  const set = (i: number) => {
    selected = label[i]!;
    cancel();
  };
  input.disabled = false;
  input.addEventListener("focus", () => input.select());
  input.addEventListener("input", () => {
    matches = find(input.value);
    active = 0;
    paint();
  });
  input.addEventListener("blur", cancel);
  input.addEventListener("keydown", (event) => {
    if (event.key === "Escape") return cancel();
    if (!matches.length) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      active = (active + (event.key === "ArrowDown" ? 1 : -1) + matches.length) % matches.length;
      paint();
    } else if (event.key === "Enter") {
      event.preventDefault();
      choose(matches[active]!);
    }
  });
  list.addEventListener("pointerdown", (event) => {
    const item = (event.target as Element).closest<HTMLElement>("[data-i]");
    if (!item) return;
    event.preventDefault();
    choose(Number(item.dataset.i));
  });
  return { label, rank, set };
}

/** A soft round light, drawn once and stamped many times. */
export function glow(size: number, core: string, mid: string, edge: string) {
  const c = document.createElement("canvas");
  c.width = c.height = size;
  const g = c.getContext("2d")!;
  const r = size / 2;
  const fill = g.createRadialGradient(r, r, 0, r, r, r);
  fill.addColorStop(0, core);
  fill.addColorStop(0.16, mid);
  fill.addColorStop(0.45, edge);
  fill.addColorStop(1, "rgba(0,0,0,0)");
  g.fillStyle = fill;
  g.fillRect(0, 0, size, size);
  return c;
}

/** The county nearest a point, within `reach` pixels. */
export function nearest(c: Counties, at: (i: number) => [number, number], px: number, py: number, reach: number) {
  let best = -1;
  let least = reach * reach;
  for (let i = 0; i < c.names.length; i++) {
    const [x, y] = at(i);
    const d = (x - px) ** 2 + (y - py) ** 2;
    if (d < least) {
      least = d;
      best = i;
    }
  }
  return best;
}
