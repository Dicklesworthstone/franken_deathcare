/** Real command output, read section by section or as the JSON an agent receives. */
import { $, embedded, esc, picker, seg } from "./lib";

export type Envelope = Record<string, any>;
export interface Reply {
  id: string;
  command: string;
  why: string;
  json: Envelope;
}
const spaced = (s: string) => s.replaceAll("_", " ");
const short = (v: unknown): string => {
  const s = typeof v === "object" && v !== null ? JSON.stringify(v) : String(v);
  return s.length > 74 ? `${s.slice(0, 40)}…${s.slice(-6)}` : s;
};
/** The leaves of `data`, as dotted paths. */
function leaves(v: unknown, path = ""): [string, string][] {
  if (Array.isArray(v)) return v.length ? v.flatMap((x, i) => leaves(x, `${path}[${i}]`)) : [[path, "none"]];
  if (v && typeof v === "object") return Object.entries(v).flatMap(([k, x]) => leaves(x, path ? `${path}.${k}` : k));
  return [[path, short(v)]];
}
const block = (name: string, body: string) => `<section><h4>${name}</h4>${body}</section>`;
const pairs = (list: [string, string][]) => `<dl>${list.map(([k, v]) => `<dt>${esc(k)}</dt><dd>${esc(v)}</dd>`).join("")}</dl>`;

export function read(r: Reply) {
  const j = r.json;
  const flags = Object.entries(j.flags as Record<string, boolean>);
  const off = flags.filter(([, v]) => !v).length;
  const data = leaves(j.data);
  const parts = [
    j.refusal
      ? block("Why it refused", `<p><code>${esc(j.refusal.code)}</code> ${esc(j.refusal.name)}. ${esc(j.refusal.what)}.</p>`)
      : block("The answer", pairs(data.slice(0, 9)) + (data.length > 9 ? `<p class="more-rows">and ${data.length - 9} more fields</p>` : "")),
    block(
      "What it rests on",
      pairs([
        ["world", j.world ? `${j.world.kind}, ${j.world.instance}` : "none bound"],
        ["as of", j.anchor.as_of],
        ["replay", `${j.certificate.class}, ${short(j.certificate.digest).slice(0, 16)}…`],
      ]),
    ),
    block(
      "Fit for a decision?",
      `<p>${j.epistemic.decision_grade ? "Yes." : `No: ${(j.epistemic.non_decision_reasons as string[]).map(spaced).join(", ")}.`}</p>`,
    ),
    block("What it doesn’t claim", `<p>${off} of ${flags.length} authority flags are off, including <code>execution_authorized</code> and <code>custody_attestation_claim</code>.</p>`),
    block(
      "What to run next",
      (j.next_actions as Envelope[]).length
        ? `<ul>${(j.next_actions as Envelope[]).map((a) => `<li><code>fdcare ${esc([a.command.verb, ...a.command.argv].join(" "))}</code> ${esc(a.why)}</li>`).join("")}</ul>`
        : "<p>Nothing further is needed.</p>",
    ),
  ];
  return `<div class="reply ${j.status}">${parts.join("")}</div>`;
}
export function view(r: Reply, raw: boolean) {
  const j = r.json;
  return `<div class="term"><p class="term-line"><span aria-hidden="true">$</span> ${esc(r.command)}</p><p class="term-status ${j.status}"><b>${esc(j.status)}</b>exit ${j.exit}</p></div><p class="term-why">${esc(r.why)}</p>${
    raw ? `<pre class="code json" tabindex="0" aria-label="JSON envelope"><code>${esc(JSON.stringify(j, null, 2))}</code></pre>` : read(r)
  }`;
}

export default function mount(root: HTMLElement) {
  const replies = embedded<Reply[]>(root, "replies");
  const out = $(root, "[data-out]");
  let current = replies[0]!;
  let raw = false;
  const draw = () => {
    out.innerHTML = view(current, raw);
  };
  picker(root, (id) => {
    current = replies.find((r) => r.id === id)!;
    draw();
  });
  seg(root, "form", (v) => {
    raw = v === "json";
    draw();
  });
}
