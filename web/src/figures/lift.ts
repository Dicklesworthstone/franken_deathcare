/** The refrigerator and its scissor lift (web/works/src/cooler.rs). */
import { bench, benchView, missing, type BenchView } from "./_bench";
import { $, fmt } from "./lib";

const stages = ["Holding at temperature", "The lift is coming up", "The door is opening", "Docking", "Rolling the tray across", "Backing off", "The door is closing", "The lift is going down"];
const TOP = 5;
export const machine: BenchView = {
  id: "lift",
  alt: "A six-bay refrigerator with numbered doors and its refrigeration plant on top. A scissor lift with a covered tray on it stands in front.",
  cams: [["whole", "Whole machine"], ["scissor", "Scissor lift"], ["ram", "Hydraulic ram"], ["unit", "Refrigeration"]],
  reads: [
    ["Deck", (s) => `${fmt(s.height! * 100)} cm`],
    ["Hydraulic pressure", (s) => `${fmt(s.pressure! / 1e6, 1)} MPa`],
    ["Air inside", (s) => `${fmt(s.air! > 200 ? s.air! - 273.15 : s.air!, 1)} °C`],
    ["Compressor", (s) => `${fmt(s.compressorRpm!)} rpm`],
    ["Power to the cooler", (s) => `${fmt(s.watts!)} W`],
  ],
  rest: { height: 0.419, pressure: 12.3e6, air: 3, compressorRpm: 0, watts: 60 },
  controls: `<button type="button" class="btn go sm" data-go>Put the tray in bay 6</button>`,
};
export const view = () => benchView(machine);

export default async function mount(root: HTMLElement) {
  const [go, says] = [$<HTMLButtonElement>(root, "[data-go]"), $(root, "[data-says]")];
  let full = false;
  /** Readings to let pass after a press, because they may be older than it. */
  let pressed = 0;
  try {
    const s = await bench(root, machine, (state) => {
      full = state[`full${TOP}`]! > 0.5;
      const text = `${stages[state.stage!] ?? ""}.`;
      if (says.textContent !== text) says.textContent = text;
      if (pressed > 0) return void pressed--;
      go.disabled = state.stage !== 0 || state.waiting! > 0;
      go.textContent = full ? "Bring bay 6 back down" : "Put the tray in bay 6";
    });
    go.addEventListener("click", () => {
      go.disabled = true;
      pressed = 2;
      s.tell({ set: [full ? "fetch" : "stow", TOP] });
    });
  } catch (error) {
    missing(root, error);
  }
}
