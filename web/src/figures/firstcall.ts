/** One first call, step by step: who acts, and whether that step runs today. */
import { $, embedded, esc, picker, reveal } from "./lib";

export interface Step {
  id: string;
  who: "world" | "agent" | "person" | "kernel";
  name: string;
  text: string;
  leaves: string;
  state: "today" | "stand" | "design";
}
export const WHO: Record<Step["who"], string> = { world: "The simulated world", agent: "The agent", person: "A person", kernel: "The rules" };
const STATE = { today: "Runs today", stand: "Stand-in today", design: "In design" };

export const view = (s: Step) => `<div class="step ${s.who}"><p class="step-who">${WHO[s.who]}<span class="status ${s.state}">${STATE[s.state]}</span></p><h4>${esc(s.name)}</h4><p>${esc(s.text)}</p><p class="leaves"><span>What it leaves behind</span>${esc(s.leaves)}</p></div>`;

export default function mount(root: HTMLElement) {
  const steps = embedded<Step[]>(root, "steps");
  const out = $(root, "[data-out]");
  picker(root, (id) => {
    out.innerHTML = view(steps.find((s) => s.id === id)!);
    reveal(out);
  });
}
