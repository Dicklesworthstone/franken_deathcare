/** Which kinds of data may flow where. Pick a square to see the rule. */
import { $, $$, embedded, esc, reveal } from "./lib";

export interface Cell {
  lane: string;
  sink: string;
  allowed: string[];
  total: number;
  refusals: [code: number, name: string][];
}
export const view = (c: Cell) =>
  `<h4>${esc(c.lane)} <span>to</span> ${esc(c.sink.toLowerCase())}</h4>${
    c.allowed.length
      ? `<p>Allowed for ${c.allowed.map((a) => `<b>${esc(a)}</b>`).join(" and ")}. ${c.total === c.allowed.length ? "" : `The other ${c.total - c.allowed.length} ways are refused.`}</p>`
      : `<p>Refused in all ${c.total} ways: raw or derived, written or read.</p>`
  }${c.refusals.length ? `<ul>${c.refusals.map(([code, name]) => `<li><code>${code}</code>${esc(name)}</li>`).join("")}</ul>` : ""}`;

export default function mount(root: HTMLElement) {
  const cells = embedded<Cell[]>(root, "cells");
  const out = $(root, "[data-out]");
  const buttons = $$<HTMLButtonElement>(root, "[data-cell]");
  const width = Number($(root, "[data-width]").dataset.width);
  const pick = (i: number) => {
    buttons.forEach((b, k) => {
      b.setAttribute("aria-pressed", String(k === i));
      b.tabIndex = k === i ? 0 : -1;
    });
    out.innerHTML = view(cells[i]!);
  };
  buttons.forEach((b, i) => {
    b.addEventListener("click", () => {
      pick(i);
      reveal(out);
    });
    b.addEventListener("keydown", (event) => {
      const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: width, ArrowUp: -width }[event.key];
      const next = step === undefined ? undefined : buttons[i + step];
      if (!next) return;
      event.preventDefault();
      pick(i + step!);
      next.focus();
    });
  });
}
