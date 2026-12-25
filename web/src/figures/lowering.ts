/** The device that lowers a casket by its own weight (web/works/src/lowering.rs). */
import { bench, benchView, missing, type BenchView } from "./_bench";
import { $, fmt, range } from "./lib";

export const machine: BenchView = {
  id: "lowering",
  alt: "A lowering device over a grave in a December cemetery, with a closed casket on its straps and a spray of flowers on the lid.",
  cams: [["whole", "Whole device"], ["gears", "Gear train"], ["governor", "Governor"], ["corner", "Mitre gears"]],
  reads: [
    ["Lowered", (s) => `${fmt(s.drop! * 100)} cm`],
    ["Speed", (s) => `${fmt(Math.abs(s.speed!) * 100, 1)} cm/s`],
    ["Governor", (s) => `${fmt(Math.abs(s.governorRpm!))} rpm`],
    ["Pull in each strap", (s) => `${fmt(s.tension!)} N`],
  ],
  rest: { drop: 0.055, speed: 0, governorRpm: 0, tension: 722 },
  controls: `<label class="range" data-range="hold"><span><b>Brake</b><output>On</output></span><input type="range" disabled aria-label="Brake" aria-valuetext="On" min="0" max="100" step="1" value="100" style="--p:100%"></label><button type="button" class="btn sm" data-raise>Crank it back up</button>`,
};
export const view = () => benchView(machine);

export default async function mount(root: HTMLElement) {
  const [raise, says] = [$<HTMLButtonElement>(root, "[data-raise]"), $(root, "[data-says]")];
  let told: ((input: string, value: number) => void) | undefined;
  let raising = false;
  const hold = range(
    root,
    "hold",
    (v) => (v >= 100 ? "On" : v <= 0 ? "Off" : `${v}%`),
    (v) => {
      raising = false;
      told?.("raise", 0);
      told?.("hold", v / 100);
    },
  );
  // A new simulated machine always starts at rest with the brake engaged,
  // even if the browser restored a previous session's slider position.
  hold.set(100);
  try {
    const s = await bench(root, machine, (state) => {
      const [drop, speed] = [state.drop!, state.speed!];
      const text = speed > 0.002 ? "Going down, and the governor is holding the speed." : speed < -0.002 ? "Coming back up by hand." : drop > 1.44 ? "At rest on the bottom." : drop > 0.07 ? "Held by the brake." : "Held by the brake. Let it off to begin.";
      if (says.textContent !== text) says.textContent = text;
      raise.disabled = drop < 0.07 || raising;
      if (raising && drop < 0.06 && speed > -0.001) {
        // Back at the top: the brake goes on again.
        raising = false;
        told?.("raise", 0);
        told?.("hold", 1);
        hold.set(100);
      }
    });
    told = (input, value) => s.tell({ set: [input, value] });
    raise.addEventListener("click", () => {
      raising = true;
      hold.set(0);
      told?.("raise", 1);
    });
  } catch (error) {
    missing(root, error);
  }
}
