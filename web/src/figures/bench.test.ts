import { expect, test } from "bun:test";
import { join } from "node:path";
import { Works, type Machine } from "../scene/works";
import { readouts, type BenchView } from "./_bench";
import { machine as hoist } from "./hoist";
import { machine as lift } from "./lift";
import { machine as lowering } from "./lowering";

const works = new Works(new WebAssembly.Module(await Bun.file(join(import.meta.dir, "../../works/pkg/works.wasm")).bytes()));
const settled = (machine: Machine) => {
  for (let i = 0; i < 20; i++) machine.step(0.1);
  return machine.state;
};
const kinds: [BenchView, () => Machine][] = [
  [hoist, () => works.machine("hoist")],
  [lift, () => works.machine("cooler").set("fill", 4).set("load", 1)],
  [lowering, () => works.machine("lowering")],
];
for (const [view, start] of kinds)
  test(`the ${view.id} page opens on what the machine reads at rest`, () => {
    expect(readouts(view, view.rest)).toBe(readouts(view, settled(start())));
  });
