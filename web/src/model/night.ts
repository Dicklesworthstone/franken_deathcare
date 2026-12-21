/**
 * A small queue: calls come in, crews go out, and people rest in a cooler until their day.
 * It runs in the page to show what a staffing question looks like. The inputs are invented.
 * Every setting is tried on the same decade of calls, so a change in the answer comes from the change you made.
 */
export interface Lever {
  /** Calls a year. */
  calls: number;
  crews: number;
  bays: number;
}
export interface Place {
  id: string;
  name: string;
  /** Minutes each way. */
  drive: number;
  /** Share of calls. */
  share: number;
}
export const places: Place[] = [
  { id: "hospital", name: "Hospital", drive: 18, share: 0.34 },
  { id: "hospice", name: "Hospice", drive: 26, share: 0.18 },
  { id: "nursing", name: "Nursing home", drive: 14, share: 0.2 },
  { id: "home", name: "A family’s home", drive: 32, share: 0.2 },
  { id: "examiner", name: "Medical examiner", drive: 38, share: 0.08 },
];
export const YEARS = 10;
export const MOST_CALLS = 1500;
/** Minutes at the door, and to settle someone in on return. */
export const AT_DOOR = 40;
export const SETTLE = 20;
/** Days in the cooler: half stay longer than this. */
export const STAY = 3.2;
const SPREAD = 0.6;
export const DAY = 1440;
export const DAYS = YEARS * 365;

export interface Case {
  /** Minutes since the decade began. */
  call: number;
  place: number;
  /** When a crew set off, reached the door, left it, and had the person in the cooler. */
  out: number;
  door: number;
  leave: number;
  home: number;
  crew: number;
  /** When the person leaves the cooler. */
  gone: number;
}

export function mulberry(seed: number) {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
interface Draw {
  at: number;
  /** The call is in a decade of `calls` a year when keep < calls / MOST_CALLS. */
  keep: number;
  place: number;
  pace: number;
  stay: number;
}
let decade: Draw[] | undefined;
/** Ten years of calls at the highest volume. Lower volumes are a subset of them. */
function draws(): Draw[] {
  if (decade) return decade;
  const random = mulberry(20261221);
  const normal = () => Math.sqrt(-2 * Math.log(1 - random())) * Math.cos(2 * Math.PI * random());
  decade = [];
  for (let at = 0; ; ) {
    at -= Math.log(1 - random()) * ((365 * DAY) / MOST_CALLS);
    if (at >= DAYS * DAY) return decade;
    let u = random();
    const place = places.findIndex((p) => (u -= p.share) < 0);
    decade.push({ at, keep: random(), place: place < 0 ? 0 : place, pace: Math.exp(0.22 * normal()), stay: STAY * DAY * Math.exp(SPREAD * normal()) });
  }
}

export function run({ calls, crews }: Pick<Lever, "calls" | "crews">): Case[] {
  const free = Array<number>(crews).fill(0);
  const share = calls / MOST_CALLS;
  const cases: Case[] = [];
  for (const d of draws()) {
    if (d.keep >= share) continue;
    let crew = 0;
    for (let i = 1; i < crews; i++) if (free[i]! < free[crew]!) crew = i;
    const drive = places[d.place]!.drive * d.pace;
    const out = Math.max(d.at, free[crew]!);
    const door = out + drive;
    const leave = door + AT_DOOR;
    const home = leave + drive + SETTLE;
    free[crew] = home;
    cases.push({ call: d.at, place: d.place, out, door, leave, home, crew, gone: home + d.stay });
  }
  return cases;
}

export interface Result {
  cases: Case[];
  /** Minutes from the call to the door. */
  typical: number;
  /** One call in ten waits longer than this. */
  slow: number;
  /** Counts of calls by wait, in ten-minute steps; the last holds everything longer. */
  waits: number[];
  /** The most people in the cooler on each day of the decade. */
  peak: Uint8Array;
  /** Days a year with more people than bays. */
  over: number;
  /** Share of the time a crew is out, and of the bays that are in use. */
  crewBusy: number;
  bayBusy: number;
}
export const STEP = 10;
export const STEPS = 19;

export function simulate(lever: Lever): Result {
  const cases = run(lever);
  const wait = cases.map((c) => c.door - c.call).sort((a, b) => a - b);
  const at = (q: number) => wait[Math.min(wait.length - 1, Math.floor(q * wait.length))] ?? 0;
  const waits = Array<number>(STEPS).fill(0);
  for (const w of wait) waits[Math.min(STEPS - 1, Math.floor(w / STEP))]!++;

  // Occupancy moves by one at every arrival and departure.
  const moves = cases.flatMap((c) => [[c.home, 1] as const, [c.gone, -1] as const]).sort((a, b) => a[0] - b[0]);
  const peak = new Uint8Array(DAYS);
  const end = DAYS * DAY;
  let here = 0;
  let last = 0;
  let personMinutes = 0;
  for (const [when, step] of [...moves, [end, 0] as const]) {
    const now = Math.min(when, end);
    personMinutes += here * (now - last);
    // Everyone here since the last move was here on every day in between.
    for (let day = Math.floor(last / DAY); day <= Math.min(DAYS - 1, Math.floor(now / DAY)); day++) if (here > peak[day]!) peak[day] = here;
    if (when >= end) break;
    here += step;
    last = now;
  }
  let over = 0;
  for (const p of peak) if (p > lever.bays) over++;
  const out = cases.reduce((s, c) => s + (Math.min(c.home, end) - Math.min(c.out, end)), 0);
  return {
    cases,
    typical: at(0.5),
    slow: at(0.9),
    waits,
    peak,
    over: over / YEARS,
    crewBusy: out / (lever.crews * end),
    bayBusy: personMinutes / (lever.bays * end),
  };
}

/** The night with the most calls between ten in the evening and six in the morning. A tie goes to the calls that come closest together, so the night doesn't depend on the crews. */
export const NIGHT_START = 22 * 60;
export const NIGHT = 8 * 60;
export interface Night {
  day: number;
  start: number;
  calls: Case[];
}
export function busiest(cases: Case[]): Night {
  const nights = new Map<number, Case[]>();
  for (const c of cases) {
    const day = Math.floor((c.call - NIGHT_START) / DAY);
    if (day < 0 || c.call - NIGHT_START - day * DAY >= NIGHT) continue;
    const list = nights.get(day);
    if (list) list.push(c);
    else nights.set(day, [c]);
  }
  const span = (l: Case[]) => l.at(-1)!.call - l[0]!.call;
  let best: [number, Case[]] = [0, []];
  for (const n of nights) if (n[1].length > best[1].length || (n[1].length === best[1].length && span(n[1]) < span(best[1]))) best = n;
  return { day: best[0], start: best[0] * DAY + NIGHT_START, calls: best[1] };
}
/** People in the cooler at a moment. */
export const inCooler = (cases: Case[], when: number) => cases.reduce((n, c) => n + (c.home <= when && c.gone > when ? 1 : 0), 0);
