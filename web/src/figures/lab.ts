/** The national twin: play a winter, drop an outage or close a county, then ask for the best recovery. */
import type { Hazard } from "../client/twin";
import type { Event, Outcome, Recovery } from "../model/twin";
import { counties, countyPicker } from "./_counties";
import { afterFrame, spread } from "./_frames";
import { COLORS, css, Nation } from "./_nation";
import { ask, open } from "./_twin";
import { $, $$, clamp, esc, fit, fmt, onFind, range, reduced, seg, soon, took, whenStill } from "./lib";

export const LISTINGS = 19_726;
export const EVERYONE = 331_449_281;
/** Thursday, January 23, 2025: the day the cold reached the most people. */
export const PEAK = 22;
export const EXTRA = 25;
const KM = 1.609344;
/** A run of freezing days, or snow on the ground in centimeters. */
export const rules: Record<Hazard, [threshold: number, name: string, text: string][]> = {
  cold: [
    [1, "1 day", "A home closes after one day at or below 32 °F"],
    [3, "3 days", "A home closes after three days in a row at or below 32 °F"],
    [5, "5 days", "A home closes after five days in a row at or below 32 °F"],
  ],
  snow: [
    [5, "2 in", "A home closes with two inches of snow on the ground"],
    [15, "6 in", "A home closes with six inches of snow on the ground"],
    [30, "12 in", "A home closes with a foot of snow on the ground"],
  ],
};

export const millions = (n: number) => (n >= 999_950 ? `${fmt(n / 1e6, 1)} million` : fmt(n));
const short = (n: number) => (n >= 999_500 ? `${fmt(n / 1e6, 1)}M` : n >= 9_950 ? `${fmt(n / 1e3)}K` : fmt(n));
/** Days of the 2025 winter in words, each kind with one formatter (`toLocaleDateString` builds one every call). */
const dates = (o: Intl.DateTimeFormatOptions) => {
  const f = new Intl.DateTimeFormat("en-US", { timeZone: "UTC", ...o });
  return (day: number) => f.format(new Date(Date.UTC(2025, 0, 1 + day)));
};
export const longDate = dates({ weekday: "long", month: "long", day: "numeric" });
const shortDate = dates({ month: "short", day: "numeric" });

/** The widest numbers a winter, an outage or the slider gives, for the room the readout keeps. */
const WIDEST: Outcome = { closed: LISTINGS, far: 88_888_888, same: 88_888_888, moved: 88_888_888, out: 88_800_000 };
const WIDEST_PLAN: Recovery = { extra: 200, best: 88_800_000, nearest: 10_090_909, cut: 88_800_000, reachable: 88_800_000 };

/** How long the page took, where the page has timed it. The page as built (`null`) keeps the room the longest time
 * will need, unseen, so its words wrap as they will once the twin runs. */
const timed = (ms: number | null | undefined, said: (time: string) => string) =>
  ms === undefined ? "" : ms === null ? `<span class="lab-soon" aria-hidden="true">${said("under 1 ms")}</span>` : said(took(ms));

/** Everyone in the country, in five groups. Without a plan the third one waits its turn. */
export function readout(o: Outcome, plan?: Recovery, ms?: number | null) {
  const rows: [key: keyof typeof COLORS, label: string, n: number | undefined][] = [
    ["same", "Nearest listing still open", o.same],
    ["placed", plan ? "Reassigned within range" : "Another listing in range", plan ? plan.best : o.moved],
    ["full", "Beyond modeled extra room", plan ? plan.reachable - plan.best : undefined],
    ["out", "No listing within ten miles", o.out],
    ["far", "Farther than ten miles already", o.far],
  ];
  return `<p class="lab-big"><b aria-label="${fmt(o.out)}">${millions(o.out)}</b><span>modeled residents lose all listings within ten miles</span></p>
<p class="lab-closed"><b>${fmt(o.closed)}</b> of ${fmt(LISTINGS)} listings closed${timed(ms, (time) => `. Model updated in <b>${time}</b>`)}</p>
<div class="lab-bar" aria-hidden="true">${rows.map(([key, , n]) => `<i style="flex-grow:${((n ?? 0) / EVERYONE).toFixed(5)};background:${css(COLORS[key])}"></i>`).join("")}</div>
<ul class="lab-key">${rows.map(([key, label, n]) => `<li${n === undefined ? ' class="wait"' : ""}><i style="background:${css(COLORS[key])}"></i><span>${label}</span><b>${n === undefined ? "" : short(n)}</b></li>`).join("")}</ul>`;
}

export function planView(o: Outcome, plan: Recovery, ms?: number | null) {
  if (!o.closed) return '<p class="plan-say">Nothing is closed, so nobody needs a new place.</p>';
  if (!plan.reachable)
    return `<p class="plan-say">${o.out ? "Everyone who lost their nearest home lost the rest too. Room elsewhere can’t reach them." : "Everyone’s nearest home is still open, so nobody needs a new place."}</p>`;
  const bar = (name: string, n: number, key: string) => `<p class="${key}"><span>${name}</span><i style="--w:${((n / plan.reachable) * 100).toFixed(1)}%"></i><b>${short(n)}</b></p>`;
  const ratio = plan.best / plan.nearest;
  const say = !plan.best
    ? plan.extra
      ? "That much extra room isn’t enough for anybody new."
      : "With no extra room, nobody new gets in."
    : !plan.nearest
      ? "Sending each to the nearest one would place nobody."
      : ratio >= 1.05
        ? `Choosing who goes where places <b>${ratio.toFixed(1)} times</b> as many as sending each to the nearest one.`
        : "Here the nearest open door is about as good as it gets.";
  return `<div class="plan-bars">${bar("Maximum flow", plan.best, "best")}${bar("Nearest open cell", plan.nearest, "near")}</div>
<p class="plan-say">${short(plan.reachable)} modeled residents have another listing in range. ${say}</p>
<p class="plan-proof"><svg class="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3.2 19 6v5.500c0 4.4-2.9 7.6-7 9.3-4.1-1.7-7-4.9-7-9.300V6z"/><path d="m9 12 2.2 2.200L15.2 10"/></svg><span><b>Tract model.</b> The minimum cut equals the maximum flow of ${fmt(plan.cut)} residents under these assumptions.${timed(ms, (time) => ` <em>${time}</em>`)}</span></p>`;
}

/** The two highest days, at least ten days apart. */
export function peaks(out: number[]) {
  const order = out.map((n, day) => [n, day] as const).sort((a, b) => b[0] - a[0]);
  const first = order[0]!;
  const second = order.find(([, day]) => Math.abs(day - first[1]) >= 10)!;
  return [first, second].filter(([n]) => n > 0);
}
export function season(out: number[], disabled = false) {
  const [W, H] = [900, 100];
  const top = Math.max(...out, 1) * 1.05;
  const at = (n: number, day: number) => `${((day / (out.length - 1)) * W).toFixed(1)} ${(H - (n / top) * H).toFixed(1)}`;
  const line = out.map((n, day) => at(n, day)).join("L");
  return `<svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" aria-hidden="true"><path class="area" d="M0 ${H}L${line}L${W} ${H}Z"/><path class="line" d="M${line}" vector-effect="non-scaling-stroke"/></svg>${peaks(out)
    .map(([n, day]) => `<button type="button" class="season-peak" data-day="${day}"${disabled ? " disabled" : ""} style="left:${(day / (out.length - 1)) * 100}%;top:${(1 - n / top) * 100}%"><b>${short(n)}</b> ${shortDate(day)}</button>`)
    .join("")}`;
}
export interface Worst {
  name: string;
  out: number;
  i: number;
}
export const worstView = (list: Worst[], on: number) =>
  list.map((w) => `<li><button type="button" data-worst="${w.i}" aria-pressed="${w.i === on}" style="--w:${((w.out / list[0]!.out) * 100).toFixed(1)}%"><span>${esc(w.name)}</span><b>${short(w.out)}</b></button></li>`).join("");

export const when = (head: string, text: string) => `<b>${esc(head)}</b><span>${esc(text)}</span>`;
export const winterText = (kind: Hazard, threshold: number) => rules[kind].find(([t]) => t === threshold)![2];

type Mode = "winter" | "circle" | "county";

function disable(root: HTMLElement) {
  for (const control of $$<HTMLButtonElement | HTMLInputElement>(root, "button,input")) control.disabled = true;
  for (const list of $$(root, "[data-list]")) {
    list.replaceChildren();
    list.removeAttribute("aria-busy");
  }
  for (const note of $$(root, "[data-tried]")) note.textContent = "Comparison unavailable";
  const lab = $(root, ".lab");
  lab.removeAttribute("aria-busy");
  if (lab.hasAttribute("data-pending")) {
    $(root, "[data-out]").textContent = "No result for this selection. Reload to try the model again.";
    $(root, "[data-plan]").replaceChildren();
  }
}

export default async function mount(root: HTMLElement) {
  try {
    await start(root);
  } catch (error) {
    disable(root);
    throw error;
  }
}

async function start(root: HTMLElement) {
  const canvas = $<HTMLCanvasElement>(root, ".lab-map canvas");
  const [out, plan, label] = [$(root, "[data-out]"), $(root, "[data-plan]"), $(root, "[data-when]")];
  const wait = $(root, "[data-wait]");
  // The calendar and the comparison use the dates in the page. Take input
  // while the network loads, before the worker and canvas can answer it.
  const chart = $(root, "[data-season]");
  const scrub = $<HTMLInputElement>(root, "[data-scrub]");
  const compare = $<HTMLButtonElement>(root, "[data-compare]");
  const lab = $(root, ".lab");
  let live = false;
  let touched = false;
  let selection = 0;
  let day = PEAK;
  const setDay = (d: number) => {
    selection++;
    day = d;
    scrub.value = String(d);
    scrub.style.setProperty("--p", `${(d / Number(scrub.max)) * 100}%`);
    scrub.setAttribute("aria-valuetext", longDate(d));
  };
  const pick = (d: number) => {
    touched = true;
    if (live) stop();
    setDay(d);
    if (live) void answer();
    else {
      label.innerHTML = when(longDate(day), winterText("cold", 3));
      if (!lab.hasAttribute("data-pending")) {
        lab.setAttribute("aria-busy", "true");
        lab.setAttribute("data-pending", "");
        for (const box of [out, plan]) {
          box.style.minHeight = `${box.getBoundingClientRect().height}px`;
          box.replaceChildren();
        }
      }
    }
  };
  scrub.addEventListener("input", () => pick(Number(scrub.value)));
  chart.addEventListener("click", (e) => {
    const peak = (e.target as Element).closest<HTMLElement>("[data-day]");
    if (peak) pick(Number(peak.dataset.day));
  });
  compare.addEventListener("click", () => {
    const fixedDay = Number(compare.dataset.compare);
    if (live) compareStudy(fixedDay);
    else {
      $<HTMLInputElement>(root, '[data-range="extra"] input').value = String(EXTRA);
      pick(fixedDay);
    }
    scrub.focus({ preventScroll: true });
    canvas.scrollIntoView({ block: "center", behavior: reduced ? "instant" : "smooth" });
  });
  for (const button of $$<HTMLButtonElement>(chart, "[data-day]")) button.disabled = false;
  scrub.disabled = compare.disabled = false;
  if (scrub.value !== scrub.defaultValue) pick(Number(scrub.value));
  const [country, places] = await Promise.all([open(root.dataset.twin!), counties()]);
  // Building the map from the country takes a quarter of a second on a phone, in one piece, and the country can come
  // back from its worker seconds after the figure started, when the reader is scrolling again. The map the page
  // arrived with stays until the reader pauses.
  await new Promise<void>((go) => whenStill(go));
  const { meta, centers } = country;
  const nation = new Nation({ ...country, fine: meta.fine, grid: meta.grid });
  const { label: name, set: showCounty } = countyPicker($(root, '[data-deck="county"]'), places, (i) => {
    if (failed || mode !== "county") return;
    selectCounty(i);
    mark();
    void answer(true);
  });
  const [lat, lon] = [centers[0].map((v) => v / 100), centers[1].map((v) => v / 100)];

  let mode: Mode = "winter";
  let [kind, miles]: [Hazard, number] = ["cold", 40];
  const threshold: Record<Hazard, number> = { cold: 3, snow: 15 };
  let county = name.indexOf("Harris County, TX");
  showCounty(county);
  function selectCounty(i: number) {
    county = i;
    showCounty(i);
  }
  let spot = { lat: lat[county]!, lon: lon[county]! };
  let extra = EXTRA;
  let playing = false;
  let outcome: Outcome | undefined;
  let failed = false;

  // After startup there is no figure loader waiting for a rejected worker
  // request. Stop playback and withhold the last map and proof on failure.
  function unavailable() {
    if (failed) return;
    failed = true;
    touched = true;
    playing = false;
    selection++;
    play.setAttribute("aria-pressed", "false");
    play.setAttribute("aria-label", "Play the winter");
    label.textContent = "Map unavailable";
    lab.setAttribute("data-pending", "");
    disable(root);
  }

  /* ---------- Drawing ---------- */
  let queued = 0;
  const paint = () => {
    queued ||= requestAnimationFrame((now) => {
      queued = 0;
      // Until the first answer is in there are no lights to draw: the canvas stays clear over the picture the page
      // arrived with, which shows that answer.
      if (!outcome) return;
      nation.paint(canvas, now);
      if (nation.moving) paint();
    });
  };
  // The first map is made a step a frame: on a phone slowed four times it held one frame for 260 to 320 ms, and now
  // its longest is 110 to 140. The canvas, sized but not drawn on, lets the picture the page arrived with show through
  // meanwhile, and until the first answer is drawn: a map drawn before it, without its lights, covered that picture
  // for a tenth of a second. Every size after that answer is drawn at once: sizing a canvas clears it, and the picture
  // under it has faded.
  let size: [w: number, h: number, ratio: number] | undefined;
  let built = false;
  fit(canvas, (w, h, ratio) => {
    size = [w, h, ratio];
    if (!built) return;
    nation.resize(w, h, ratio, w < 600 ? 4 : 14);
    if (outcome) nation.paint(canvas);
  });
  for (let made: typeof size; size && made !== size; ) {
    made = size;
    await spread(nation.resizing(made[0], made[1], made[2], made[0] < 600 ? 4 : 14));
  }
  built = true;
  if (size) {
    // The stations nearest each point of the weather, which the first answer's paint would find in its own frame,
    // found a slice a frame after the map's last step.
    await afterFrame();
    await spread(nation.preparing(kind));
  }

  /* ---------- Asking ---------- */
  const event = (): Event =>
    mode === "winter" ? { kind, threshold: threshold[kind], day } : mode === "circle" ? { kind: "circle", ...spot, km: miles * KM } : { kind: "county", county };
  const title = () => {
    if (mode === "winter") return when(longDate(day), winterText(kind, threshold[kind]));
    if (mode === "circle") {
      const i = nearest(spot);
      return when(`${lat[i] === spot.lat && lon[i] === spot.lon ? "" : "Near "}${name[i]}`, `Every listing within ${miles} miles closes`);
    }
    return when(name[county]!, "Every listing in the county closes");
  };
  function nearest(p: { lat: number; lon: number }) {
    let [best, least] = [0, Infinity];
    const wide = Math.cos((p.lat * Math.PI) / 180);
    for (let i = 0; i < lat.length; i++) {
      const d = (lat[i]! - p.lat) ** 2 + ((lon[i]! - p.lon) * wide) ** 2;
      if (d < least) [best, least] = [i, d];
    }
    return best;
  }
  // The worker solves for the last closure it applied. Keep one caller in
  // charge of both steps and let edits replace the pending closure in place.
  let pending: { spread: boolean } | undefined;
  let running: Promise<void> | undefined;
  let slow = false;
  let spent = 0;
  function answer(spread = false, replan = false) {
    if (failed) return;
    if (!replan || (!pending && !outcome)) pending = { spread };
    return running ??= update().catch((error) => {
      if (!outcome) throw error; // The initial answer is awaited by mount.
      unavailable();
    }).finally(() => {
      running = undefined;
      lab.removeAttribute("aria-busy");
    });
  }
  async function update() {
    lab.setAttribute("aria-busy", "true");
    for (;;) {
      const next = pending;
      const e = event();
      const heading = title();
      const weather = e.kind === "cold" || e.kind === "snow" ? e : undefined;
      const applied = next && await Promise.all([
        ask("apply", { event: e }),
        weather && ask("readings", { kind: weather.kind, day: weather.day }),
      ]);
      if (failed) return;
      if (next !== pending) continue;
      const result = applied?.[0][0].outcome ?? outcome!;
      const field = weather && applied?.[1] ? { kind: weather.kind, values: applied[1][0].values } : undefined;
      // The day's weather, worked out a slice a frame while the worker finds the plan, so that the frame publishing
      // the day only draws it.
      const sheet = field && spread(nation.weathering(field));
      // A room edit needs only a new plan. During playback a slow device
      // shows the unallocated counts until the reader pauses.
      let room, solved;
      do {
        room = extra;
        solved = result.closed && !(playing && slow) ? await ask("recover", { extra: room }) : undefined;
      } while (!failed && next === pending && room !== extra);
      await sheet;
      if (failed) return;
      if (next !== pending) continue;

      // Publish the date, map, counts and cut together, with no worker
      // round trip during which the previous day's totals could show.
      const share = solved?.[0].share;
      if (applied) {
        const [[{ state }, ms]] = applied;
        outcome = result;
        spent = ms;
        nation.field = field;
        nation.marks = e.kind === "circle" ? [{ lat: e.lat, lon: e.lon, km: e.km }] : e.kind === "county" ? [{ lat: lat[e.county]!, lon: lon[e.county]!, label: name[e.county]! }] : [];
        const from = e.kind === "circle" ? e : { lat: lat[county]!, lon: lon[county]!, km: 60 };
        nation.show(state, share, next.spread && !reduced && !weather ? from : undefined);
        label.innerHTML = heading;
      } else nation.placed(share);
      out.innerHTML = readout(result, solved?.[0].recovery, spent);
      if (solved) {
        slow = solved[1] > 70;
        plan.innerHTML = planView(result, solved[0].recovery, solved[1]);
      } else {
        plan.innerHTML = result.closed ? '<p class="plan-say">Pause to solve this day.</p>' : planView(result, { extra, best: 0, nearest: 0, cut: 0, reachable: 0 });
      }
      paint();
      pending = undefined;
      return;
    }
  }

  /* ---------- The winter ---------- */
  const play = $<HTMLButtonElement>(root, "[data-play]");
  async function year() {
    const chosen = { kind, threshold: threshold[kind] };
    const [{ out: days }] = await ask("season", chosen);
    if (failed || kind !== chosen.kind || threshold[kind] !== chosen.threshold) return day;
    chart.innerHTML = season(days);
    return peaks(days)[0]?.[1] ?? PEAK;
  }
  let until = 0;
  /** Counts the starts, so a clock left over from before a pause stops itself. */
  let turn = 0;
  function run(from: number, to: number) {
    if (from >= meta.days - 1) from = 1;
    setDay(from);
    until = to;
    playing = true;
    play.setAttribute("aria-pressed", "true");
    play.setAttribute("aria-label", "Pause the winter");
    out.removeAttribute("aria-live");
    void step(++turn);
  }
  function stop() {
    if (!playing) return;
    playing = false;
    play.setAttribute("aria-pressed", "false");
    play.setAttribute("aria-label", "Play the winter");
    out.setAttribute("aria-live", "polite");
    void answer();
  }
  async function step(mine: number) {
    const on = () => playing && mine === turn;
    while (on()) {
      const from = performance.now();
      await answer();
      if (!on()) return;
      if (day >= until) return stop();
      await new Promise((done) => setTimeout(done, Math.max(16, 150 - (performance.now() - from))));
      if (on()) setDay(day + 1);
    }
  }
  play.addEventListener("click", () => {
    touched = true;
    if (playing) stop();
    else run(day, meta.days - 1);
  });
  const ruleButtons = $$(root, '[data-seg="rule"] button');
  const rule = seg(root, "rule", (v) => void change(kind, Number(v)).catch(unavailable));
  const hazard = seg(root, "hazard", (v) => void change(v as Hazard, threshold[v as Hazard]).catch(unavailable));
  async function change(k: Hazard, t: number, fixedDay?: number) {
    touched = true;
    stop();
    kind = k;
    threshold[k] = t;
    rules[k].forEach(([value, text], i) => {
      ruleButtons[i]!.dataset.v = String(value);
      ruleButtons[i]!.textContent = text;
    });
    rule.set(String(t));
    if (fixedDay !== undefined) {
      // The comparison has an explicit date. A new chart may arrive later.
      setDay(fixedDay);
      void answer();
      await year();
      return;
    }
    // A slow seasonal sweep must not replace a later click on the calendar.
    const mine = ++selection;
    const peak = await year();
    if (mine !== selection) return;
    setDay(peak);
    void answer();
  }

  /* ---------- An outage, or a county ---------- */
  const lists: Record<"circle" | "county", { el: HTMLElement; note: HTMLElement; list: Worst[] }> = {
    circle: { el: $(root, '[data-list="circle"]'), note: $(root, '[data-tried="circle"]'), list: [] },
    county: { el: $(root, '[data-list="county"]'), note: $(root, '[data-tried="county"]'), list: [] },
  };
  const rank = (which: "circle" | "county", lost: number[], ms: number, apart = 0) => {
    if (failed) return;
    const l = lists[which];
    l.list = [];
    for (const [n, i] of lost.map((n, i) => [n, i] as const).sort((a, b) => b[0] - a[0])) {
      if (l.list.length === 6 || !n) break;
      const clear = l.list.every((w) => Math.hypot((lat[i]! - lat[w.i]!) * 111.2, (lon[i]! - lon[w.i]!) * 111.2 * Math.cos((lat[i]! * Math.PI) / 180)) > apart);
      if (clear) l.list.push({ name: name[i]!, out: n, i });
    }
    l.note.textContent = `${fmt(lost.length)} tried in ${took(ms)}`;
    mark(which);
    l.el.removeAttribute("aria-busy");
  };
  const mark = (which = mode) => {
    if (failed || which === "winter") return;
    const { el, list } = lists[which];
    const on = which === "county" ? county : list.find((w) => lat[w.i] === spot.lat && lon[w.i] === spot.lon)?.i ?? -1;
    el.innerHTML = worstView(list, on);
  };
  let later = 0;
  const search = async (which: "circle" | "county") => {
    if (failed) return;
    if (which === "county") {
      const [{ out: lost }, ms] = await ask("sweep", { counties: name.length });
      return rank(which, lost, ms);
    }
    const request = later;
    const km = miles * KM;
    const [{ out: lost }, ms] = await ask("circles", { km, lat, lon });
    if (request === later && km === miles * KM) rank(which, lost, ms, km * 1.4);
  };
  range(root, "miles", (v) => `${v} miles`, (v) => {
    if (failed || miles === v) return;
    miles = v;
    // The old buttons belong to a different radius. Clear their source too:
    // moving the pin during the wait calls mark() again.
    const l = lists.circle;
    l.list = [];
    l.el.replaceChildren();
    clearTimeout(later);
    l.note.textContent = `Checking ${miles} miles…`;
    if (mode !== "circle") {
      // A restored hidden slider needs no sweep until the reader opens it.
      l.el.removeAttribute("aria-busy");
      return;
    }
    l.el.setAttribute("aria-busy", "true");
    void answer();
    later = window.setTimeout(() => void search("circle").catch(unavailable), 260);
  });
  for (const which of ["circle", "county"] as const)
    lists[which].el.addEventListener("click", (e) => {
      const button = (e.target as Element).closest<HTMLElement>("[data-worst]");
      if (!button) return;
      const i = Number(button.dataset.worst);
      if (which === "circle") spot = { lat: lat[i]!, lon: lon[i]! };
      else selectCounty(i);
      mark();
      $(lists[which].el, `[data-worst="${i}"]`).focus({ preventScroll: true });
      void answer(true);
    });

  /* ---------- The map as a control ---------- */
  const place = (e: PointerEvent) => {
    const box = canvas.getBoundingClientRect();
    // A drag keeps hold of the pointer past the edge of the map.
    return nation.place(clamp(e.clientX - box.left, 0, box.width), clamp(e.clientY - box.top, 0, box.height));
  };
  const press = (e: PointerEvent) => {
    if (mode === "county") selectCounty(nearest(place(e)));
    else spot = place(e);
    mark();
    void answer(true);
  };
  let dragging = false;
  /** A finger has landed and not moved. It may be about to scroll the page, so the map waits to see. */
  let resting = false;
  let before = spot;
  canvas.addEventListener("pointerdown", (e) => {
    if (mode === "winter" || !e.isPrimary || e.button) return;
    resting = e.pointerType === "touch";
    before = spot;
    if (!resting) press(e);
    if (mode !== "circle") return;
    dragging = true;
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!e.isPrimary) return;
    if (dragging) {
      resting = false;
      spot = place(e);
      void answer();
    } else if (mode === "county" && e.pointerType === "mouse") {
      const i = nearest(place(e));
      nation.marks = [{ lat: lat[county]!, lon: lon[county]!, label: i === county ? name[county]! : undefined }, ...(i === county ? [] : [{ lat: lat[i]!, lon: lon[i]!, label: name[i]!, faint: true }])];
      paint();
    } else if (mode === "circle" && e.pointerType === "mouse") {
      nation.marks = [{ ...spot, km: miles * KM }, { ...place(e), km: miles * KM, faint: true }];
      paint();
    }
  });
  canvas.addEventListener("pointerup", (e) => {
    if (!e.isPrimary) return;
    if (resting) press(e);
    else if (dragging) mark();
    dragging = resting = false;
  });
  // The finger was scrolling after all: the outage goes back where it was.
  canvas.addEventListener("pointercancel", (e) => {
    if (!e.isPrimary) return;
    if (dragging && !resting) {
      spot = before;
      mark();
      void answer();
    }
    dragging = resting = false;
  });
  canvas.addEventListener("pointerleave", () => {
    if (dragging || mode === "winter") return;
    nation.marks = nation.marks.slice(0, 1).map((m) => (mode === "county" ? { ...m, label: name[county]! } : m));
    paint();
  });

  // The arrow keys move the outage half its own radius at a time.
  const arrows: Record<string, [north: number, east: number]> = { ArrowUp: [1, 0], ArrowDown: [-1, 0], ArrowRight: [0, 1], ArrowLeft: [0, -1] };
  canvas.addEventListener("keydown", (e) => {
    const way = arrows[e.key];
    if (!way || mode !== "circle") return;
    e.preventDefault();
    const step = (miles * KM) / 2 / 111.2;
    spot = {
      lat: Math.min(71, Math.max(19, spot.lat + way[0] * step)),
      lon: Math.min(-66, Math.max(-179, spot.lon + (way[1] * step) / Math.cos((spot.lat * Math.PI) / 180))),
    };
    mark();
    void answer();
  });

  /* ---------- Switching ---------- */
  const decks = $$(root, "[data-deck]");
  const modes = seg(root, "mode", (v) => enter(v as Mode));
  function enter(m: Mode, apply = true) {
    touched = true;
    stop();
    mode = m;
    root.dataset.mode = m;
    if (m === "circle") canvas.tabIndex = 0;
    else canvas.removeAttribute("tabindex");
    for (const d of decks) d.hidden = d.dataset.deck !== m;
    if (apply) void answer(true);
    if (m !== "winter" && !lists[m].list.length && !lists[m].el.hasAttribute("aria-busy")) {
      lists[m].el.setAttribute("aria-busy", "true");
      void search(m).catch(unavailable);
    }
  }
  const room = range(root, "extra", (v) => `${v}%`, (v) => {
    extra = v;
    replan();
  });
  const replan = soon(() => void answer(false, true));
  function compareStudy(fixedDay: number) {
    stop();
    modes.set("winter");
    hazard.set("cold");
    extra = EXTRA;
    room.set(extra);
    if (mode !== "winter") enter("winter", false);
    void change("cold", 3, fixedDay).catch(unavailable);
  }

  /* ---------- Starting ---------- */
  // The words beside the map change length from day to day, and a readout that grew would push the controls and the
  // page below down while a winter plays. At each width the readout and the plan hold the height of the longest they
  // can say, wherever they sit: on a phone the plan is under the controls, but the study and the chapter follow it,
  // and a plan saying "Nothing is closed" moved them 200 px. A hidden copy, filled with the widest numbers the twin
  // gives, is measured afresh whenever the window's width changes (the big number's size follows it, not only the
  // column's).
  // The first hold is set before the twin's first answer replaces the words the page was built with, so no frame
  // shows the shorter ones.
  const side = $(root, ".lab-side");
  const held = [out, plan];
  let measured = "";
  const keep = () => {
    // Narrower than any reader's screen makes it (a full-page capture passes through a window one pixel wide): the
    // words would wrap to no real height, so nothing is measured or held from it.
    if (out.clientWidth < 200) return;
    const now = `${innerWidth} ${out.clientWidth}`;
    if (now !== measured) {
      measured = now;
      const copy = side.cloneNode(true) as HTMLElement;
      copy.setAttribute("aria-hidden", "true");
      for (const named of copy.querySelectorAll("[id]")) named.removeAttribute("id");
      // As wide as the column. A phone gives the column no box and shows its parts in the figure's flow, each as wide
      // as the readout: the copy gets a box of that width.
      const wide = side.getBoundingClientRect().width;
      copy.style.cssText = `position:absolute;visibility:hidden;width:${wide || out.getBoundingClientRect().width}px${wide ? "" : ";display:grid"}`;
      const [wideOut, widePlan] = [$(copy, "[data-out]"), $(copy, "[data-plan]")];
      wideOut.innerHTML = readout(WIDEST, WIDEST_PLAN, 0.5);
      widePlan.innerHTML = planView(WIDEST, WIDEST_PLAN, 0.5);
      const pairs = [[out, wideOut], [plan, widePlan]] as const;
      for (const [, wide] of pairs) wide.style.minHeight = "";
      side.after(copy);
      // Exact heights, fractions and all: a rounded one could hold a pixel more than the words need.
      const room = pairs.map(([, wide]) => `${wide.getBoundingClientRect().height}px`);
      copy.remove();
      held.forEach((e, i) => (e.style.minHeight = room[i]!));
    }
  };
  keep();
  // The figure's own size changes with the window's width even where the held parts' sizes don't.
  new ResizeObserver(keep).observe(root);
  // Form restoration does not fire an input event. Read the control again
  // after the download and keep autoplay off for a reader-selected date.
  if (Number(scrub.value) !== day) pick(Number(scrub.value));
  live = true;
  await answer();
  if (failed) return;
  lab.removeAttribute("data-pending");
  play.disabled = false;
  for (const button of $$<HTMLButtonElement>(root, "[data-seg] button")) button.disabled = false;
  wait.hidden = true;
  void year().catch(unavailable);
  onFind("lab", (id) => {
    if (failed) return;
    modes.set(id);
    enter(id as Mode);
    if (id === "winter" && !reduced) run(1, meta.days - 1);
  });
  // Once half the map is in view, the first cold wave plays up to its worst day. Scrolling away pauses it, and coming back picks it up again.
  let next: [from: number, to: number] | undefined = reduced ? undefined : [1, PEAK];
  new IntersectionObserver(
    (entries) => {
      const seen = entries.at(-1)!;
      if (playing && !seen.isIntersecting) {
        next = [day, until];
        stop();
      } else if (next && !playing && !touched && seen.intersectionRatio >= 0.5) {
        run(...next);
        next = undefined;
      }
    },
    { threshold: [0, 0.5] },
  ).observe(canvas);
}
