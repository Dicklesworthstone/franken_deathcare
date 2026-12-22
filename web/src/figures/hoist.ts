/** The cremation chamber's door and the machine that lifts it, which waits for a signature (web/works/src/hoist.rs). */
import { bench, benchView, missing, type BenchView } from "./_bench";
import { $, fmt } from "./lib";

const stages = ["Bolted shut", "Drawing the bolt", "Lifting", "Open", "Coming down", "Shooting the bolt"];
export const machine: BenchView = {
  id: "hoist",
  alt: "A cremation chamber with its door shut. Above it a motor drives a train of gears, a brake and two roller chains.",
  cams: [["whole", "Whole machine"], ["gears", "Gear train"], ["brake", "Brake"], ["bolt", "Bolt"]],
  reads: [
    ["Door", (s) => `${fmt(s.door! * 100)} cm`],
    ["Motor", (s) => `${fmt(Math.abs(s.motorRpm!))} rpm`],
    ["Load on the shaft", (s) => `${fmt(Math.abs(s.torque!), 1)} N·m`],
    ["Brake gap", (s) => `${fmt(s.brakeGap! * 1000, 2)} mm`],
    ["Hot face", (s) => `${fmt(s.hotFace! - 273.15)} °C`],
  ],
  rest: { door: 0, motorRpm: 0, torque: 0, brakeGap: 0, hotFace: 1144 },
  controls: `<button type="button" class="toggle" data-sign aria-pressed="false"><i></i>Signed release</button><button type="button" class="btn go sm" data-want>Ask for the door</button>`,
};
export const view = () => benchView(machine);

export default async function mount(root: HTMLElement) {
  const [sign, want, says] = [$<HTMLButtonElement>(root, "[data-sign]"), $<HTMLButtonElement>(root, "[data-want]"), $(root, "[data-says]")];
  let signed = false;
  let opening = false;
  /** Readings for which a refusal stays up, and for which the buttons keep what was just pressed. */
  let [refused, pressed] = [0, 0];
  const show = () => {
    sign.setAttribute("aria-pressed", String(signed));
    want.textContent = opening ? "Close the door" : "Ask for the door";
  };
  try {
    const s = await bench(root, machine, (state) => {
      const stage = state.stage!;
      if (pressed > 0) pressed--;
      else {
        // The engine has the last word: it spends a signature when the door is shut again.
        signed = state.signed! > 0;
        opening = stage >= 1 && stage <= 3;
        show();
      }
      // A signature answers the refusal, though the machine's lamp may still be blinking.
      if (signed) refused = 0;
      else if (state.refused! > 0) refused = 60;
      else if (refused > 0) refused--;
      const [text, tone] =
        refused > 0
          ? ["Refused. Nobody has signed this release, so the bolt stays shot.", "no"]
          : stage === 0 && signed
            ? ["Signed. Ask for the door and it will open.", "ok"]
            : [`${stages[stage] ?? ""}.`, stage ? "ok" : ""];
      if (says.textContent !== text) says.textContent = text!;
      says.className = `bench-says ${tone}`;
    });
    sign.addEventListener("click", () => {
      [signed, refused, pressed] = [!signed, 0, 2];
      show();
      s.tell({ set: ["sign", Number(signed)] });
    });
    want.addEventListener("click", () => {
      s.tell({ set: ["want", Number(!opening)] });
      // Without a signature it will only be refused.
      if (opening || signed) [opening, pressed] = [!opening, 2];
      show();
    });
  } catch (error) {
    missing(root, error);
  }
}
