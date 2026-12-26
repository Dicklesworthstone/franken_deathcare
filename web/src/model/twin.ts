/**
 * The national twin in the page: 331 million residents at census tract centers, every screened funeral
 * listing, and the winter's weather readings. The rules are the atlas's (scripts/us_weather.py and
 * scripts/us_headroom.py), and model/twin.test.ts holds the answers to that solver's, to the resident.
 */

export interface Meta {
  layout: { name: string; count: number; width: number; delta: boolean }[];
  bytes: number;
  days: number;
  start: string;
  miles: number;
  grid: number;
  fine: number;
  missing: number;
  residents: number;
  tracts: number;
  cells: number;
  listings: number;
  stations: number;
}

/** What goes wrong. Snow is in centimeters, the threshold for cold is a run of days at or below freezing. */
export type Event =
  | { kind: "none" }
  | { kind: "cold" | "snow"; threshold: number; day: number }
  | { kind: "circle"; lat: number; lon: number; km: number }
  | { kind: "county"; county: number };

/** What an event does to each tract. */
export const FAR = 0; // More than ten miles from any listing before anything happens.
export const SAME = 1; // The nearest listing is still open.
export const MOVED = 2; // The nearest listing closed and another is within ten miles.
export const OUT = 3; // Every listing within ten miles closed.

export interface Outcome {
  /** Listings closed. */
  closed: number;
  /** Residents, by what happened to their tract. */
  far: number;
  same: number;
  moved: number;
  out: number;
}
export interface Recovery {
  extra: number;
  /** The most displaced residents the open listings can take, over every possible assignment. */
  best: number;
  /** How many get in when everyone goes to the nearest open listing. */
  nearest: number;
  /** An upper bound found without the assignment. Equal to `best`, it proves nothing better exists. */
  cut: number;
  /** Displaced residents with somewhere open within ten miles. */
  reachable: number;
}

const EARTH = 6_371_008.8;
const MILE = 1609.344;

/** Reads the byte planes tools/twin.py writes. */
export function unpack(bytes: Uint8Array, meta: Meta) {
  if (bytes.length !== meta.bytes) throw Error(`The twin's file is ${bytes.length} bytes, expected ${meta.bytes}`);
  const columns: Record<string, Int32Array> = {};
  let at = 0;
  for (const { name, count, width, delta } of meta.layout) {
    const out = new Int32Array(count);
    for (let k = 0; k < width; k++) for (let i = 0; i < count; i++) out[i]! |= bytes[at++]! << (8 * k);
    if (delta) {
      let sum = 0;
      for (let i = 0; i < count; i++) {
        const v = out[i]!;
        sum += v & 1 ? -((v + 1) >> 1) : v >> 1;
        out[i] = sum;
      }
    }
    columns[name] = out;
  }
  return columns;
}

const DEGREE = Math.PI / 180;
function vectors(lat: ArrayLike<number>, lon: ArrayLike<number>, per: number) {
  const out = new Float64Array(lat.length * 3);
  for (let i = 0; i < lat.length; i++) {
    const [a, b] = [(lat[i]! / per) * DEGREE, (lon[i]! / per) * DEGREE];
    out[i * 3] = Math.cos(a) * Math.cos(b);
    out[i * 3 + 1] = Math.cos(a) * Math.sin(b);
    out[i * 3 + 2] = Math.sin(a);
  }
  return out;
}

export class Twin {
  readonly lat: Int32Array;
  readonly lon: Int32Array;
  readonly people: Int32Array;
  readonly cellLat: Int32Array;
  readonly cellLon: Int32Array;
  readonly cellCounty: Int32Array;
  readonly listings: Int32Array;
  /** Where the weather stations are, in hundredths of a degree. */
  readonly stations: Record<"cold" | "snow", [lat: Int32Array, lon: Int32Array]>;
  readonly #cold: Int32Array;
  readonly #snow: Int32Array;
  readonly #cellCold: Int32Array;
  readonly #cellSnow: Int32Array;
  readonly #tractAt: Float64Array;
  readonly #cellAt: Float64Array;
  #cellsByZ?: Uint32Array;
  /** Every listing cell within ten miles of a tract, nearest first: cells[first[i] .. first[i + 1]]. */
  readonly #first: Int32Array;
  readonly #cells: Uint16Array;
  /** Tracts whose nearest listing is in a cell, before anything happens. */
  readonly base: Float64Array;
  /** Tracts with each cell in their list, for events that touch only a few cells. */
  readonly #tractsFirst: Int32Array;
  readonly #tracts: Int32Array;
  readonly #countyCells = new Map<number, number[]>();
  readonly closed: Uint8Array;
  readonly state: Uint8Array;
  /** After `recover`, how much of each displaced tract found room, from 0 to 255. */
  readonly share: Uint8Array;
  readonly #seen: Int32Array;
  readonly #gone: Int32Array;
  #round = 0;
  #event: Event = { kind: "none" };
  readonly within: number;

  constructor(
    bytes: Uint8Array,
    readonly meta: Meta,
  ) {
    const c = unpack(bytes, meta);
    const column = (name: string) => {
      const found = c[name];
      if (!found) throw Error(`The twin's file has no ${name}`);
      return found;
    };
    this.lat = column("tractLat");
    this.lon = column("tractLon");
    this.people = column("residents");
    this.cellLat = column("cellLat");
    this.cellLon = column("cellLon");
    this.cellCounty = column("cellCounty");
    this.listings = column("listings");
    this.stations = { cold: [column("coldLat"), column("coldLon")], snow: [column("snowLat"), column("snowLon")] };
    this.#cellCold = column("cellCold");
    this.#cellSnow = column("cellSnow");
    this.#cold = column("cold");
    this.#snow = column("snow");
    this.#tractAt = vectors(this.lat, this.lon, meta.fine);
    this.#cellAt = vectors(this.cellLat, this.cellLon, meta.grid);
    const [tracts, cells] = [this.lat.length, this.cellLat.length];
    this.closed = new Uint8Array(cells);
    this.state = new Uint8Array(tracts);
    this.share = new Uint8Array(tracts);
    this.#seen = new Int32Array(tracts);
    this.#gone = new Int32Array(cells);
    this.base = new Float64Array(cells);

    /* Neighbors within ten miles, from buckets a fifth of a degree on a side. */
    const limit = meta.miles * MILE;
    const SIDE = 0.2;
    const buckets = new Map<number, number[]>();
    const key = (y: number, x: number) => y * 4096 + x;
    for (let j = 0; j < cells; j++) {
      const k = key(Math.floor(this.cellLat[j]! / meta.grid / SIDE), Math.floor((this.cellLon[j]! / meta.grid + 180) / SIDE));
      const bucket = buckets.get(k);
      if (bucket) bucket.push(j);
      else buckets.set(k, [j]);
      const county = this.cellCounty[j]!;
      const same = this.#countyCells.get(county);
      if (same) same.push(j);
      else this.#countyCells.set(county, [j]);
    }
    const [t, s] = [this.#tractAt, this.#cellAt];
    const reach = 2 * Math.sin((limit + 1) / (2 * EARTH));
    const reach2 = reach * reach;
    this.#first = new Int32Array(tracts + 1);
    let near = new Uint16Array(1 << 21);
    let used = 0;
    let within = 0;
    const [found, far] = [new Int32Array(cells), new Float64Array(cells)];
    for (let i = 0; i < tracts; i++) {
      const [lat, lon] = [this.lat[i]! / meta.fine, this.lon[i]! / meta.fine + 180];
      const [y, x] = [Math.floor(lat / SIDE), Math.floor(lon / SIDE)];
      const wide = Math.ceil(0.146 / Math.cos(lat * DEGREE) / SIDE);
      let n = 0;
      for (let dy = -1; dy <= 1; dy++)
        for (let dx = -wide; dx <= wide; dx++) {
          const bucket = buckets.get(key(y + dy, x + dx));
          if (!bucket) continue;
          for (const j of bucket) {
            const d = (t[i * 3]! - s[j * 3]!) ** 2 + (t[i * 3 + 1]! - s[j * 3 + 1]!) ** 2 + (t[i * 3 + 2]! - s[j * 3 + 2]!) ** 2;
            if (d > reach2) continue;
            const metres = 2 * EARTH * Math.asin(Math.min(1, Math.sqrt(d) / 2));
            if (Math.round(metres) > limit) continue;
            // Insertion keeps the list in order. Equal distances keep the lower cell, as the solver does.
            const rank = Math.round(metres * 1e6);
            let at = n++;
            while (at > 0 && (far[at - 1]! > rank || (far[at - 1]! === rank && found[at - 1]! > j))) {
              far[at] = far[at - 1]!;
              found[at] = found[at - 1]!;
              at--;
            }
            far[at] = rank;
            found[at] = j;
          }
        }
      if (used + n > near.length) {
        const more = new Uint16Array(near.length * 2);
        more.set(near);
        near = more;
      }
      for (let k = 0; k < n; k++) near[used + k] = found[k]!;
      used += n;
      this.#first[i + 1] = used;
      if (n) {
        this.base[found[0]!]! += this.people[i]!;
        within += this.people[i]!;
      }
    }
    this.#cells = near.slice(0, used);
    this.within = within;

    this.#tractsFirst = new Int32Array(cells + 1);
    for (const j of this.#cells) this.#tractsFirst[j + 1]!++;
    for (let j = 0; j < cells; j++) this.#tractsFirst[j + 1]! += this.#tractsFirst[j]!;
    this.#tracts = new Int32Array(used);
    const next = this.#tractsFirst.slice(0, cells);
    for (let i = 0; i < tracts; i++) for (let e = this.#first[i]!; e < this.#first[i + 1]!; e++) this.#tracts[next[this.#cells[e]!]!++] = i;
  }

  /** How many tract-to-listing pairs are within ten miles. */
  get links() {
    return this.#cells.length;
  }

  /** What every station of a kind read on a day: whole degrees Celsius or centimeters of snow. */
  readings(kind: "cold" | "snow", day: number) {
    const table = kind === "cold" ? this.#cold : this.#snow;
    return Int8Array.from({ length: table.length / this.meta.days }, (_, i) => table[i * this.meta.days + day]!);
  }

  #trigger(e: Extract<Event, { threshold: number }>) {
    const { days, missing } = this.meta;
    const table = e.kind === "cold" ? this.#cold : this.#snow;
    const hit = new Uint8Array(table.length / days);
    for (let i = 0; i < hit.length; i++) {
      const at = i * days + e.day;
      if (e.kind === "snow") hit[i] = Number(table[at]! !== missing && table[at]! >= e.threshold);
      else {
        // The whole run has to be measured. Before the record starts, nothing is known.
        let run = e.day + 1 >= e.threshold;
        for (let k = 0; run && k < e.threshold; k++) run = table[at - k]! !== missing && table[at - k]! <= 0;
        hit[i] = Number(run);
      }
    }
    return hit;
  }

  #cellsWithin(lat: number, lon: number, km: number) {
    const c = vectors([lat], [lon], 1);
    const s = this.#cellAt;
    // A sweep tests thousands of centers. On the unit sphere the change in
    // z cannot exceed the chord, which cannot exceed the arc. Allow a metre
    // of slack in both filters and leave the boundary to the arc test below.
    // This also works across the date line and at the poles.
    const order = this.#cellsByZ ??= Uint32Array.from({ length: this.closed.length }, (_, j) => j)
      .sort((a, b) => s[a * 3 + 2]! - s[b * 3 + 2]!);
    const reach = (km * 1000 + 1) / EARTH;
    const low = c[2]! - reach, high = c[2]! + reach;
    let left = 0, right = order.length;
    while (left < right) {
      const mid = (left + right) >>> 1;
      if (s[order[mid]! * 3 + 2]! < low) left = mid + 1;
      else right = mid;
    }
    const out: number[] = [];
    for (let i = left; i < order.length; i++) {
      const j = order[i]!;
      if (s[j * 3 + 2]! > high) break;
      const d2 = (c[0]! - s[j * 3]!) ** 2 + (c[1]! - s[j * 3 + 1]!) ** 2 + (c[2]! - s[j * 3 + 2]!) ** 2;
      if (d2 > reach * reach) continue;
      if (2 * EARTH * Math.asin(Math.min(1, Math.sqrt(d2) / 2)) <= km * 1000) out.push(j);
    }
    return out;
  }

  /** Closes the listings an event touches and works out what that does to every tract. */
  apply(event: Event): Outcome {
    const { closed, state, people } = this;
    this.#event = event;
    closed.fill(0);
    let count = 0;
    const shut = (j: number) => {
      closed[j] = 1;
      count += this.listings[j]!;
    };
    if (event.kind === "cold" || event.kind === "snow") {
      const hit = this.#trigger(event);
      const link = event.kind === "cold" ? this.#cellCold : this.#cellSnow;
      for (let j = 0; j < closed.length; j++) if (link[j]! && hit[link[j]! - 1]!) shut(j);
    } else if (event.kind === "circle") this.#cellsWithin(event.lat, event.lon, event.km).forEach(shut);
    else if (event.kind === "county") (this.#countyCells.get(event.county) ?? []).forEach(shut);
    const totals = [0, 0, 0, 0];
    for (let i = 0; i < state.length; i++) {
      const v = this.#status(i);
      state[i] = v;
      totals[v]! += people[i]!;
    }
    const [far, same, moved, out] = totals as [number, number, number, number];
    return { closed: count, far, same, moved, out };
  }

  /** Residents with nothing open within ten miles on each day of the winter, under one rule. The event on show stays as it was. */
  season(kind: "cold" | "snow", threshold: number) {
    const shown = this.#event;
    const out = Array.from({ length: this.meta.days }, (_, day) => this.apply({ kind, threshold, day }).out);
    this.apply(shown);
    return out;
  }

  #status(i: number) {
    const [from, to] = [this.#first[i]!, this.#first[i + 1]!];
    if (from === to) return FAR;
    if (!this.closed[this.#cells[from]!]) return SAME;
    for (let e = from + 1; e < to; e++) if (!this.closed[this.#cells[e]!]) return MOVED;
    return OUT;
  }

  /** Residents who lose every listing within ten miles when these cells close. Looks only at tracts that could notice. */
  #lose(cells: number[]) {
    const round = ++this.#round;
    for (const j of cells) this.#gone[j] = round;
    let out = 0;
    for (const j of cells)
      for (let k = this.#tractsFirst[j]!; k < this.#tractsFirst[j + 1]!; k++) {
        const i = this.#tracts[k]!;
        if (this.#seen[i] === round) continue;
        this.#seen[i] = round;
        let open = false;
        for (let e = this.#first[i]!; !open && e < this.#first[i + 1]!; e++) open = this.#gone[this.#cells[e]!] !== round;
        if (!open) out += this.people[i]!;
      }
    return out;
  }
  loseCounty(county: number) {
    return this.#lose(this.#countyCells.get(county) ?? []);
  }
  loseCircle(lat: number, lon: number, km: number) {
    return this.#lose(this.#cellsWithin(lat, lon, km));
  }

  /**
   * The most displaced residents that open listings could take if each can serve `extra` percent more
   * than it does now. A maximum flow from groups of tracts with the same choices to listings with that
   * much room, and a cut of the same size that proves it.
   */
  recover(extra: number): Recovery {
    const { state, people, closed, base, share } = this;
    const groups = new Map<string, { people: number; options: number[]; tracts: number[] }>();
    const nearest = new Map<number, number>();
    let reachable = 0;
    for (let i = 0; i < state.length; i++) {
      if (state[i] !== MOVED) continue;
      const options: number[] = [];
      for (let e = this.#first[i]!; e < this.#first[i + 1]!; e++) if (!closed[this.#cells[e]!]) options.push(this.#cells[e]!);
      const n = people[i]!;
      reachable += n;
      nearest.set(options[0]!, (nearest.get(options[0]!) ?? 0) + n);
      const key = String.fromCharCode(...options.sort((a, b) => a - b));
      const group = groups.get(key);
      if (group) {
        group.people += n;
        group.tracts.push(i);
      } else groups.set(key, { people: n, options, tracts: [i] });
    }
    const room = (j: number) => Math.floor((base[j]! * extra) / 100);
    const sites = new Map<number, number>();
    let edges = groups.size;
    for (const g of groups.values()) {
      edges += g.options.length;
      for (const j of g.options) if (!sites.has(j)) sites.set(j, sites.size);
    }
    const flow = new Flow(groups.size + sites.size + 2, edges + sites.size);
    const sink = groups.size + sites.size + 1;
    let g = 1;
    const calls: number[] = [];
    for (const { people: n, options } of groups.values()) {
      calls.push(flow.add(0, g, n));
      for (const j of options) flow.add(g, groups.size + 1 + sites.get(j)!, n + 1);
      g++;
    }
    for (const [j, k] of sites) flow.add(groups.size + 1 + k, sink, room(j));
    const { value, cut } = flow.maximum();
    if (cut !== value) throw Error("The recovery plan has no proof");
    share.fill(0);
    g = 0;
    for (const { people: n, tracts } of groups.values()) {
      const placed = Math.round(255 * (1 - flow.left(calls[g++]!) / n));
      for (const i of tracts) share[i] = placed;
    }
    let fixed = 0;
    for (const [j, n] of nearest) fixed += Math.min(n, room(j));
    return { extra, best: value, nearest: fixed, cut, reachable };
  }
}

/** Dinic's algorithm on paired arcs, without recursion. */
export class Flow {
  #head: Int32Array;
  #to: Int32Array;
  #next: Int32Array;
  #room: Float64Array;
  #used = 0;
  constructor(
    readonly nodes: number,
    edges: number,
  ) {
    this.#head = new Int32Array(nodes).fill(-1);
    this.#to = new Int32Array(edges * 2);
    this.#next = new Int32Array(edges * 2);
    this.#room = new Float64Array(edges * 2);
  }
  add(a: number, b: number, room: number) {
    const e = this.#used;
    this.#to[e] = b;
    this.#room[e] = room;
    this.#next[e] = this.#head[a]!;
    this.#to[e + 1] = a;
    this.#next[e + 1] = this.#head[b]!;
    this.#head[a] = e;
    this.#head[b] = e + 1;
    this.#used += 2;
    return e;
  }
  /** Room left on an arc. */
  left = (e: number) => this.#room[e]!;
  /** The largest flow from node 0 to the last node, and the capacity of a cut between them. */
  maximum() {
    const [to, next, room] = [this.#to, this.#next, this.#room];
    const sink = this.nodes - 1;
    const [level, queue, path] = [new Int32Array(this.nodes), new Int32Array(this.nodes), new Int32Array(this.nodes)];
    const spread = () => {
      level.fill(-1);
      level[0] = 0;
      let n = 1;
      queue[0] = 0;
      for (let i = 0; i < n; i++)
        for (let e = this.#head[queue[i]!]!; e >= 0; e = next[e]!)
          if (room[e]! > 0 && level[to[e]!]! < 0) {
            level[to[e]!] = level[queue[i]!]! + 1;
            queue[n++] = to[e]!;
          }
      return level[sink]! >= 0;
    };
    let value = 0;
    while (spread()) {
      const cursor = this.#head.slice();
      let depth = 0;
      let at = 0;
      for (;;) {
        if (at === sink) {
          let least = Infinity;
          for (let i = 0; i < depth; i++) least = Math.min(least, room[path[i]!]!);
          let back = 0;
          for (let i = depth - 1; i >= 0; i--) {
            const e = path[i]!;
            room[e]! -= least;
            room[e ^ 1]! += least;
            if (!room[e]) back = i;
          }
          value += least;
          depth = back;
          at = to[path[back]! ^ 1]!;
          continue;
        }
        let e = cursor[at]!;
        while (e >= 0 && !(room[e]! > 0 && level[to[e]!]! === level[at]! + 1)) e = next[e]!;
        cursor[at] = e;
        if (e >= 0) {
          path[depth++] = e;
          at = to[e]!;
        } else {
          if (!depth) break;
          level[at] = -1;
          at = to[path[--depth]! ^ 1]!;
        }
      }
    }
    // Everything still reachable from the source is one side of the cut.
    let cut = 0;
    for (let e = 0; e < this.#used; e += 2) if (level[to[e + 1]!]! >= 0 && level[to[e]!]! < 0) cut += room[e]! + room[e + 1]!;
    return { value, cut };
  }
}

/* ---------- The map ---------- */

/** An Albers equal-area cone, as d3-geo's geoAlbersUsa draws it at scale 1. */
function cone(rotate: number, centerLon: number, centerLat: number, p0: number, p1: number, scale: number, dx: number, dy: number) {
  const s0 = Math.sin(p0 * DEGREE);
  const n = (s0 + Math.sin(p1 * DEGREE)) / 2;
  const c = 1 + s0 * (2 * n - s0);
  const r0 = Math.sqrt(c) / n;
  const raw = (lon: number, lat: number): [number, number] => {
    const r = Math.sqrt(c - 2 * n * Math.sin(lat * DEGREE)) / n;
    const a = lon * DEGREE * n;
    return [r * Math.sin(a), r0 - r * Math.cos(a)];
  };
  const [cx, cy] = raw(centerLon, centerLat);
  return {
    to(lon: number, lat: number): [number, number] {
      const [x, y] = raw(((lon + rotate + 540) % 360) - 180, lat);
      return [dx + (x - cx) * scale, dy - (y - cy) * scale];
    },
    from(px: number, py: number): [lon: number, lat: number] {
      const x = (px - dx) / scale + cx;
      const y = r0 - ((dy - py) / scale + cy);
      const lon = Math.atan2(x, y) / n / DEGREE - rotate;
      // Far enough off the map there is no such latitude, so the nearest one stands in.
      const sine = (c - (x * x + y * y) * n * n) / (2 * n);
      return [((lon + 540) % 360) - 180, Math.asin(Math.min(1, Math.max(-1, sine))) / DEGREE];
    },
  };
}
const main = cone(96, -0.6, 38.7, 29.5, 45.5, 1, 0, 0);
const alaska = cone(154, -2, 58.5, 55, 65, 0.35, -0.307, 0.201);
const hawaii = cone(157, -3, 19.9, 8, 18, 1, -0.205, 0.212);
const part = (lon: number, lat: number) => (lat > 50 ? alaska : lon < -140 && lat < 30 ? hawaii : main);
/** Where a place goes on the national map, with Alaska and Hawaii set in at the lower left. */
export const project = (lon: number, lat: number) => part(lon, lat).to(lon, lat);
/** The longitude and latitude under a point of the map. */
export function unproject(x: number, y: number): [lon: number, lat: number] {
  if (y >= 0.12 && y < 0.234 && x >= -0.425 && x < -0.214) return alaska.from(x, y);
  if (y >= 0.166 && y < 0.234 && x >= -0.214 && x < -0.115) return hawaii.from(x, y);
  return main.from(x, y);
}
/** How far a kilometer goes on the map near a place. */
export const kilometer = (lon: number, lat: number) => (part(lon, lat) === alaska ? 0.35 : 1) / (EARTH / 1000);
