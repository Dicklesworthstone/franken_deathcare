import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { escape, repo } from "./layout";
import { scopeAt } from "./scope";

const repoRoot = resolve(import.meta.dir, "../..");

/** What a figure is. `rust` runs the project's compiled code in the page, `live` computes in the page, `registry` was read from the repository when the site was built. */
export type Kind = "rust" | "live" | "registry";
const KIND: Record<Kind, string> = {
  rust: "WASM",
  live: "In this tab",
  registry: "Fixed",
};

export const ICONS = {
  bolt: '<path d="M13 2.8 5.5 13.500H11l-1 7.700 7.500-10.700H12z" fill="currentColor" stroke="none"/>',
  down: '<path d="M12 5v14M6 13l6 6 6-6"/>',
  right: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  out: '<path d="M8 6h10v10M18 6 6 18"/>',
  menu: '<path d="M4 8h16M4 16h16"/>',
  check: '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
  cross: '<path d="M6 6l12 12M18 6 6 18"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.6-3.6"/>',
  agent: '<rect x="5" y="7" width="14" height="11" rx="3"/><path d="M12 3v4M9.5 12h.01M14.5 12h.01M9 15h6"/>',
  none: '<circle cx="12" cy="12" r="8.2"/><path d="m6.3 17.7 11.4-11.4"/>',
  flame: '<path d="M12 2.8c3.4 4 5.2 7 5.2 10a5.2 5.2 0 0 1-10.4 0c0-3 1.8-6 5.2-10z"/>',
  redo: '<path d="M4 12a8 8 0 1 0 2.6-5.9M4 4v5h5"/>',
  play: '<path d="M8 5.5v13l10.5-6.5z" fill="currentColor"/>',
  pause: '<path d="M9 6v12M15 6v12" stroke-width="3"/>',
  lock: '<rect x="5" y="10.5" width="14" height="9.5" rx="2.4"/><path d="M8.2 10.5V7.8a3.8 3.8 0 0 1 7.6 0v2.7"/>',
  code: '<path d="m8 7-5 5 5 5M16 7l5 5-5 5"/>',
  pin: '<path d="M12 21c4.6-5 7-8.3 7-11.4A7 7 0 0 0 5 9.6C5 12.7 7.4 16 12 21z"/><circle cx="12" cy="9.6" r="2.4"/>',
  shield: '<path d="M12 3.2 19 6v5.500c0 4.4-2.9 7.6-7 9.3-4.1-1.7-7-4.9-7-9.300V6z"/><path d="m9 12 2.2 2.200L15.2 10"/>',
  clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7v5.300l3.4 2"/>',
  coins: '<ellipse cx="12" cy="7" rx="7" ry="3"/><path d="M5 7v5c0 1.7 3.1 3 7 3s7-1.3 7-3V7M5 12v5c0 1.7 3.1 3 7 3s7-1.3 7-3v-5"/>',
  doc: '<path d="M7 3.500h7l4 4V20.500H7zM14 3.500V8h4M10 12h5M10 15.500h5"/>',
  person: '<circle cx="12" cy="8" r="3.6"/><path d="M5 20c.6-3.9 3.3-6 7-6s6.4 2.1 7 6"/>',
} as const;
export const icon = (name: keyof typeof ICONS) =>
  `<svg class="i i-${name}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name]}</svg>`;

/** A heading with one phrase picked out: `Follow *each person*.` */
export const title = (s: string) => escape(s).replace(/\*(.+?)\*/g, '<em class="g">$1</em>');
/** Inline copy: `code`, **bold** and [links](url). The text is ours, and is escaped all the same. */
export const copy = (s: string) =>
  escape(s)
    .replace(/`(.+?)`/g, "<code>$1</code>")
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/\[(.+?)\]\((.+?)\)/g, (_, text, to) => `<a class="txt" href="${to}">${text}</a>`);

export interface Chapter {
  id: string;
  number: string;
  label: string;
  title: string;
  thesis: string;
  /** Three or four numbers that set the scale of the chapter. */
  facts: [value: string, label: string][];
  sections: [id: string, label: string][];
  /** One plain sentence for search results and link previews. */
  blurb: string;
  /** Alt text for the share image. */
  alt: string;
}

/** `art` is a photograph of the town or a machine (media/scene/<name>.webp), or markup to use in its place. */
export const chapterOpen = (c: Chapter, art = "") => `
<div class="chapter on-${c.id}" data-chapter="${c.id}">
<section class="opener" aria-labelledby="${c.id}-title"><div class="opener-art">${art || `<img src="/media/scene/${c.id}.webp" width="1600" height="900" alt="" loading="lazy" decoding="async">`}</div>
<div class="wrap" id="${c.id}"><div class="opener-copy reveal"><p class="joint"><i></i><b>${c.number}</b>${escape(c.label)} · <span data-scope="${c.id}">${escape(scopeAt(c.id))}</span></p><h2 class="d2" id="${c.id}-title">${title(c.title)}</h2><p class="lede">${copy(c.thesis)}</p></div><b class="opener-n" aria-hidden="true">${c.number}</b>
<dl class="facts reveal">${c.facts.map(([v, l]) => `<div><dt>${escape(l)}</dt><dd>${escape(v)}</dd></div>`).join("")}</dl>
<ul class="jump reveal">${c.sections.map(([id, label]) => `<li><a class="chip" href="#${id}">${escape(label)}${icon("down")}</a></li>`).join("")}</ul></div></section>`;
export const chapterClose = "</div>";

/** `wide` puts the figure under its heading. `split` and `flip` put them side by side, heading first or figure first. `half` is one of a `duo`. */
/** The heading of every section drawn so far, and its introduction with the names of its figures, for the search index. */
export const introduced = new Map<string, [heading: string, intro: string]>();
export function section(o: { id: string; title: string; kicker?: string; more?: [text: string, href: string]; body: string; layout?: "wide" | "split" | "flip" | "half" }) {
  introduced.set(o.id, [o.title.replaceAll("*", ""), `${(o.kicker ?? "").replace(/[*`]/g, "")} ${[...o.body.matchAll(/data-fig="(\w+)"/g)].map(([, name]) => name).join(" ")}`]);
  const side = `${o.kicker ? `<p class="kicker">${copy(o.kicker)}</p>` : ""}${o.more ? `<a class="more" href="${o.more[1]}">${escape(o.more[0])}${icon("right")}</a>` : ""}`;
  return `<section class="sec ${o.layout ?? "wide"}" id="${o.id}" aria-labelledby="${o.id}-title"><div class="wrap sec-grid"><header class="sec-head reveal"><h3 class="d3" id="${o.id}-title">${title(o.title)}</h3><div>${side}</div></header><div class="sec-body">${o.body}</div></div></section>`;
}
/** Two smaller sections side by side. */
export const duo = (a: string, b: string) => `<div class="wrap duo">${a}${b}</div>`;

/** Whether a figure writes how long its engine took in its heading: its module takes kernel or showTook from lib.ts. Only
 *  these headings get the slot, which keeps its room while it is empty (engine.css): one that never filled would keep
 *  it for nothing. */
const timed = (name: string) => {
  const file = join(import.meta.dir, "figures", `${name}.ts`);
  return existsSync(file) && /import \{[^}]*\b(?:kernel|showTook)\b[^}]*\} from "\.\/lib"/.test(readFileSync(file, "utf8"));
};

/** A figure: a line that says what to do with it, the thing itself, and where its numbers come from. */
export function figure(o: { name: string; todo: string; kind: Kind; source?: string; sourceLabel?: string; note?: string; body: string; className?: string; data?: string }) {
  const name = o.source?.split("/").at(-1);
  if (o.source && !o.source.startsWith("http") && !existsSync(join(repoRoot, o.source))) throw Error(`${o.name} links to ${o.source}, which isn't in the repository`);
  const source = o.source
    ? `<a class="src" href="${o.source.startsWith("http") ? o.source : `${repo}/blob/main/${o.source}`}" title="${escape(o.source)}">${escape(o.sourceLabel ?? name!)}${icon("out")}</a>`
    : "";
  return `<figure class="fig reveal ${o.className ?? ""}" id="fig-${o.name}" data-fig="${o.name}"${o.data ?? ""}>
<div class="fig-head"><p class="todo">${escape(o.todo)}</p><p class="fig-tags">${source}<span class="kind ${o.kind}">${o.kind === "rust" ? icon("bolt") : ""}<span data-scope="${o.name}">${escape(scopeAt(o.name))}</span> · ${KIND[o.kind]}${o.kind === "rust" && timed(o.name) ? "<b data-took></b>" : ""}</span></p></div>
<div class="fig-body">${o.body}</div>${o.note ? `
<figcaption class="fig-foot">${copy(o.note)}</figcaption>` : ""}</figure>`;
}

export const seg = (name: string, label: string, options: [value: string, text: string][], on: string, disabled = false) =>
  `<div class="seg" role="group" aria-label="${escape(label)}" data-seg="${name}">${options
    .map(([v, text]) => `<button type="button" data-v="${v}" aria-pressed="${v === on}"${disabled ? " disabled" : ""}>${escape(text)}</button>`)
    .join("")}</div>`;
export const range = (name: string, label: string, min: number, max: number, step: number, value: number, shown: string) =>
  `<label class="range" data-range="${name}"><span><b>${escape(label)}</b><output>${escape(shown)}</output></span><input type="range" disabled aria-label="${escape(label)}" aria-valuetext="${escape(shown)}" min="${min}" max="${max}" step="${step}" value="${value}" style="--p:${((value - min) / (max - min)) * 100}%"></label>`;
export const toggle = (name: string, label: string, on = false) =>
  `<button type="button" class="toggle" data-toggle="${name}" aria-pressed="${on}" disabled><i></i>${escape(label)}</button>`;
/** Embeds data for a figure's script in its markup, so the figure needs no second request. */
export const embed = (name: string, data: unknown) =>
  `<script type="application/json" data-embed="${name}">${JSON.stringify(data).replaceAll("<", "\\u003c")}</script>`;
export const grouped = (n: number) => n.toLocaleString("en-US");
