/** Build side only. The fine network stays offline. Compare its retained
 * totals with the published study, then run the tract solver on the bytes
 * that the local site serves. Never substitute one edition for the other. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { gunzipSync } from "node:zlib";
import type reference from "../data/twin-check.json";
import type edition from "../data/twin.json";
import { digest, webRoot } from "./distribution";
import { Twin, type Meta } from "./model/twin";

const read = (file: string) => readFileSync(join(webRoot, file));

export const studyDate = "2025-01-22";
export const inputs = {
  "twin.bin": "8c6ac5d5ef7f8bc9b475237b82e127be3238cd4bdbe966b5a7ff3b81327184c3",
  "twin.json": "b7469a021648bd30c20d3926c58c357afcdb328e45cffe5c1178c3fffacb113e",
  "twin-check.json": "59cd4a6d6b3564c1a476bad629269a8d5e15ab6841286d67428efbf458ace25a",
};

export function compareNetworks(packed: Buffer, meta: Meta) {
  const control = read("data/twin-check.json");
  const source = read("data/twin.json");
  const { full, blockGroups, source: origin, ...network } = JSON.parse(source.toString()) as typeof edition;
  assert.equal(meta.start, "2025-01-01", "Wrong winter observation date");
  assert.deepEqual(meta, network, "Map metadata differs from the local edition");
  assert.deepEqual({
    "twin.bin": digest(packed), "twin.json": digest(source), "twin-check.json": digest(control),
  }, inputs, "Network edition changed. Recompute the independent controls before updating these identities.");
  assert.equal(full.storm, studyDate);
  const day = (Date.parse(studyDate) - Date.parse(meta.start)) / 86_400_000;
  const event = { kind: "cold", threshold: 3, day } as const;
  const extra = 25;
  const answers = (JSON.parse(control.toString()) as typeof reference).answers;
  const referenceDay = answers.find(({ ask }) => ask.kind === event.kind && ask.day === day && ask.threshold === event.threshold);
  assert(referenceDay, "Missing independent tract calculation for the comparison date");
  const twin = new Twin(gunzipSync(packed), meta);
  const outcome = twin.apply(event);
  const plan = twin.recover(extra);
  assert.equal(outcome.out, referenceDay.outside);
  assert.equal(outcome.moved, referenceDay.reachable);
  assert.deepEqual([extra, plan.best, plan.nearest], referenceDay.curve.find(([space]) => space === extra));
  assert.equal(plan.cut, plan.best, "Recovery must equal the cut on this network");

  const atlas = read("../scripts/US_ATLAS.md").toString();
  const published = atlas.split("| January 22, 2025 scenario | Keep unknown |")[1]?.split("\n\n")[0];
  const beyond = published?.match(/^\| Residents newly outside ten miles \| ([\d,]+) \|/m);
  const headroom = atlas.split("Use the January 22 scenario above.")[1]?.match(/^\| 25% \| ([\d,]+) \| ([\d,]+) \|/m);
  assert(beyond && headroom, "Cannot identify the published January 22 block-group study");
  const count = (s: string) => Number(s.replaceAll(",", ""));
  const fine = { outside: count(beyond[1]!), best: count(headroom[2]!) };
  assert.equal(fine.outside, full.outside);
  assert.deepEqual([extra, fine.best, count(headroom[1]!)], full.curve.find(([space]) => space === extra));
  const tract = { outside: outcome.out, best: plan.best, cut: plan.cut };
  return { event, extra, tract, fine, blockGroups, origin };
}
