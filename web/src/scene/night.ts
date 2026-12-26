/** Where everybody is at each minute of the practice company's night, and how its clock runs. */
import type { Entry } from "../client/practice";
import { BAYS, minute, NIGHT, people, type Trip } from "../model/shift";
import type { Live } from "./town";

/** Minutes of the night that pass in a second while every van is parked. */
const PACE = 13;
/** While a van is out the clock follows it down the road, and this is how much faster than life it drives. */
const HURRY = 1.6;
/** Seconds that six in the morning is held before the night starts again. */
const HOLD = 9;
const VANS = 2;

export interface Moment {
  live: Live;
  pins: [spot: string, height: number, tone: string, head: string, text: string][];
}
const named: Record<string, [title: string, to: string]> = {
  hospital: ["Hospital", "the hospital"],
  hospice: ["Hospice", "the hospice"],
  nursing: ["Nursing home", "a nursing home"],
  home: ["A family’s home", "a family’s home"],
  examiner: ["Medical examiner", "the medical examiner"],
};
/** The leg being driven at a minute of the night: from when to when, and by whom. */
const leg = (drives: Trip[], now: number) => {
  for (const t of drives) {
    if (now >= t.out && now < t.door) return { trip: t, back: false, from: t.out, to: t.door };
    if (now >= t.leave && now < t.home) return { trip: t, back: true, from: t.leave, to: t.home };
  }
};
export function moment(entries: Entry[], drives: Trip[], now: number): Moment {
  const all = people(entries, now);
  const cooled = all.filter((p) => typeof p.spot === "number").length;
  const outside = all.filter((p) => p.spot === "receiving" || p.spot === "between").length;
  const waiting = drives.filter((t) => t.call <= now && t.door > now);
  const vans = Array.from({ length: VANS }, (_, i) => {
    const t = drives.find((x) => x.van === i && x.out <= now && x.home > now);
    if (!t) return null;
    const back = now >= t.leave;
    return { place: t.place, along: back ? (now - t.leave) / (t.home - t.leave) : Math.min(1, (now - t.out) / (t.door - t.out)), back };
  });
  const full = outside > 0 && cooled >= BAYS;
  const alert = all.find((p) => typeof p.spot === "number" && (p.mismatch || p.identityReview));
  const cooler = alert ? `Cooler · bay ${alert.spot} on hold` : "Cooler";
  const held = all.some((p) => p.objection);
  const sold = entries.some((e) => e.id === "grave-sold" && minute(e) <= now);
  const pins: Moment["pins"] = [
    ["cooler", 6.4, full || alert ? "no" : "cold", cooler, full ? `Full, ${outside} waiting outside` : `${cooled} of ${BAYS} bays in use`],
    ["crematory", 7.6, held ? "no" : "sign", "Crematory", held ? "1002 is on hold: a relative objects" : "Opens for a signed release"],
    ["grave", 4, "may", "Grave 214", sold ? "Sold once" : "Surveyed"],
  ];
  for (const t of waiting) pins.push([t.place, t.place === "hospital" ? 9 : t.place === "nursing" ? 13 : 8, "no", named[t.place]![0], `First call, case ${t.id}`]);
  vans.forEach((v, i) => v && (v.back || v.along < 1) && pins.push([`van${i}`, 3.2, "may", `Van ${i + 1}`, v.back ? "Bringing them into care" : `To ${named[v.place]![1]}`]));
  return { live: { bays: BAYS, occupied: cooled, vans, waiting: waiting.map((t) => t.place), minutes: now }, pins };
}

/** Moves a van and says how much of its way is behind it. */
export type Drives = (van: number, place: string, back: boolean, share: number, seconds: number) => number;

/** The clock on the wall. It runs fast while nothing moves, and keeps step with a van that is out. */
export class Clock {
  playing = false;
  private held = 0;
  private pace = PACE;
  constructor(readonly drives: Trip[], public minutes: number) {}
  set(minutes: number) {
    this.minutes = minutes;
    this.held = 0;
  }
  run(seconds: number, drive: Drives) {
    if (!this.playing || seconds <= 0) return;
    if (this.minutes >= NIGHT) {
      if ((this.held += seconds) > HOLD) this.set(0);
      return;
    }
    const on = leg(this.drives, this.minutes);
    if (!on) {
      // Never past the moment a van sets off.
      const next = Math.min(NIGHT, ...this.drives.flatMap((t) => [t.out, t.leave]).filter((m) => m > this.minutes));
      this.pace += (PACE - this.pace) * Math.min(1, seconds * 2);
      this.minutes = Math.min(next, this.minutes + seconds * this.pace);
      return;
    }
    const share = drive(on.trip.van, on.trip.place, on.back, (this.minutes - on.from) / (on.to - on.from), seconds * HURRY);
    const then = share >= 1 ? on.to : on.from + share * (on.to - on.from);
    this.pace = 2;
    this.minutes = Math.max(this.minutes, then);
  }
}
