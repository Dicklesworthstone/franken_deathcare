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
