import { escape, repo } from "./layout";

/** What a figure is. `live` computes in the page, `registry` was read from the repository at build time, `design` is planned work. */
export type Kind = "live" | "registry" | "design" | "example";
const KIND: Record<Kind, string> = {
  live: "Computed in this page",
  registry: "Read from the repository",
  design: "In design",
  example: "Worked example",
};

export const ICONS = {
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

/** A share image: the chapter's headline beside a photograph of one of its figures (src/share.ts). */
export interface Card {
  figure: string;
  crop?: string;
  steps?: ({ click: string } | { fill: [selector: string, text: string] } | { wait: number })[];
  headline?: string;
  line: string;
}
export interface Chapter {
  id: string;
  number: string;
  label: string;
  title: string;
  thesis: string;
  sections: [id: string, label: string][];
  /** One plain sentence for search results and link previews. */
  blurb: string;
  card: Card;
}

export const chapterOpen = (c: Chapter) => `
<div class="chapter" data-chapter="${c.id}">
<section class="opener" aria-labelledby="${c.id}-title"><div class="wrap opener-grid reveal" id="${c.id}"><p class="opener-num"><span aria-hidden="true">${c.number}</span>${escape(c.label)}</p>
<h2 class="d2" id="${c.id}-title">${title(c.title)}</h2><div class="opener-side"><p class="lede">${copy(c.thesis)}</p>
<ul class="opener-index">${c.sections.map(([id, label]) => `<li><a href="#${id}">${escape(label)}</a></li>`).join("")}</ul></div></div></section>`;
export const chapterClose = "</div>";

export function section(o: { id: string; title: string; kicker?: string; more?: [text: string, href: string]; body: string; layout?: "wide" | "split" }) {
  const head = `<h3 class="d3" id="${o.id}-title">${title(o.title)}</h3>${o.kicker ? `<p class="kicker">${copy(o.kicker)}</p>` : ""}${o.more ? `<a class="more" href="${o.more[1]}">${escape(o.more[0])}${icon("right")}</a>` : ""}`;
  return `<section class="sec ${o.layout === "split" ? "split" : ""}" id="${o.id}" aria-labelledby="${o.id}-title"><div class="wrap sec-grid"><div class="sec-head reveal">${head}</div><div class="sec-body">${o.body}</div></div></section>`;
}

/** A figure: a line that says what to do with it, the thing itself, and where its numbers come from. */
export function figure(o: { name: string; todo: string; kind: Kind; source?: string; sourceLabel?: string; note?: string; body: string; className?: string }) {
  const name = o.source?.split("/").at(-1);
  const source = o.source
    ? `<a class="src" href="${o.source.startsWith("http") ? o.source : `${repo}/blob/main/${o.source}`}" title="${escape(o.source)}">${escape(o.sourceLabel ?? name!)}</a>`
    : "";
  return `<figure class="fig reveal ${o.className ?? ""}" id="fig-${o.name}" data-fig="${o.name}">
<div class="fig-head"><p class="todo">${escape(o.todo)}</p><p class="fig-tags"><span class="kind ${o.kind}">${KIND[o.kind]}</span>${source}</p></div>
<div class="fig-body">${o.body}</div>${o.note ? `
<figcaption class="fig-foot">${copy(o.note)}</figcaption>` : ""}</figure>`;
}

export const seg = (name: string, label: string, options: [value: string, text: string][], on: string) =>
  `<div class="seg" role="group" aria-label="${escape(label)}" data-seg="${name}">${options
    .map(([v, text]) => `<button type="button" data-v="${v}" aria-pressed="${v === on}">${escape(text)}</button>`)
    .join("")}</div>`;
export const range = (name: string, label: string, min: number, max: number, step: number, value: number, shown: string) =>
  `<label class="range" data-range="${name}"><span><b>${escape(label)}</b><output>${escape(shown)}</output></span><input type="range" aria-label="${escape(label)}" min="${min}" max="${max}" step="${step}" value="${value}" style="--p:${((value - min) / (max - min)) * 100}%"></label>`;
export const toggle = (name: string, label: string, on = false) =>
  `<button type="button" class="toggle" data-toggle="${name}" aria-pressed="${on}"><i></i>${escape(label)}</button>`;
/** Embeds data for a figure's script in its markup, so the figure needs no second request. */
export const embed = (name: string, data: unknown) =>
  `<script type="application/json" data-embed="${name}">${JSON.stringify(data).replaceAll("<", "\\u003c")}</script>`;
export const status = (kind: "today" | "stand" | "design", text?: string) =>
  `<span class="status ${kind}">${escape(text ?? { today: "Runs today", stand: "Stand-in today", design: "In design" }[kind])}</span>`;
export const grouped = (n: number) => n.toLocaleString("en-US");
