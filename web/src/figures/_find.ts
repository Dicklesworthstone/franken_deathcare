/** Search over the whole page: sections, acts, interlocks, commands and refusals. Loads its index the first time it opens. */
import { esc, wanted } from "./lib";

/** What a result opens: a place on the page, and the item to show there. `also` is searched but not shown. */
export type Entry = [kind: string, title: string, sub: string, chapter: string, to: string, figure?: string, id?: string, also?: string];
const SHOWN = 24;

/** Titles that begin with the first word come first, then places on the page, then titles that contain every word, then the rest. */
const rank = ([kind, name]: Entry, words: string[]) => {
  const title = name.toLowerCase();
  if (!words.length || title.startsWith(words[0]!)) return 0;
  return kind === "Section" || kind === "Chapter" ? 1 : words.every((w) => title.includes(w)) ? 2 : 3;
};

let finder: ReturnType<typeof build> | undefined;
let entries: { entry: Entry; text: string }[] = [];
let index: "missing" | "loading" | "ready" | "failed" = "missing";
/** Enter was pressed before the index arrived. */
let eager = false;

const nothing = (typed: string) =>
  index === "ready" ? `Nothing matches “${esc(typed)}”.` : index === "failed" ? "The search index didn’t load. Close this and open it again to retry." : "Loading…";

function build() {
  const d = document.createElement("dialog");
  d.className = "finder";
  d.setAttribute("aria-label", "Search this site");
  d.innerHTML = `<label><svg class="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.6-3.6"/></svg><span class="sr">Search</span><input type="search" role="combobox" aria-expanded="true" aria-controls="find-list" autocomplete="off" spellcheck="false" placeholder="Acts, refusals, commands, sections"></label><ul id="find-list" role="listbox" aria-label="Results"></ul>`;
  document.body.append(d);
  const input = d.querySelector("input")!;
  const list = d.querySelector("ul")!;
  let active = 0;
  const mark = (to: number) => {
    const links = [...list.querySelectorAll<HTMLElement>("a")];
    if (!links.length) return input.removeAttribute("aria-activedescendant");
    active = (to + links.length) % links.length;
    links.forEach((a, i) => a.setAttribute("aria-selected", String(i === active)));
    links[active]!.scrollIntoView({ block: "nearest" });
    input.setAttribute("aria-activedescendant", links[active]!.id);
  };
  const draw = () => {
    const words = input.value.toLowerCase().split(/\s+/).filter(Boolean);
    const hits = entries
      .filter(({ text }) => words.every((w) => text.includes(w)))
      .map((e) => ({ ...e, score: rank(e.entry, words) }))
      .sort((a, b) => a.score - b.score)
      .slice(0, SHOWN);
    list.innerHTML = hits.length
      ? hits
          .map(({ entry: [kind, title, sub, chapter, to, figure, id] }, i) => `<li role="presentation"><a role="option" id="find-${i}" tabindex="-1" class="on-${chapter}" href="${to}"${figure ? ` data-figure="${figure}" data-id="${esc(id!)}"` : ""}><span class="micro">${kind}</span><b>${esc(title)}</b><small>${esc(sub)}</small></a></li>`)
          .join("")
      : `<li class="none" role="presentation">${nothing(input.value)}</li>`;
    mark(0);
    if (eager && index === "ready") {
      eager = false;
      list.querySelector("a")?.click();
    }
  };
  input.addEventListener("input", () => {
    eager = false;
    draw();
  });
  input.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      mark(active + (event.key === "ArrowDown" ? 1 : -1));
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (index === "loading") eager = true;
      else list.querySelectorAll("a")[active]?.click();
    }
  });
  list.addEventListener("click", (event) => {
    const a = (event.target as Element).closest("a");
    if (!a) return;
    d.close();
    const { figure, id } = a.dataset;
    if (!figure || !id) return;
    wanted.set(figure, id);
    dispatchEvent(new CustomEvent("find", { detail: { figure, id } }));
  });
  d.addEventListener("click", (event) => event.target === d && d.close());
  d.addEventListener("close", () => {
    input.value = "";
    eager = false;
  });
  return { d, draw };
}

async function load() {
  index = "loading";
  try {
    const response = await fetch(document.body.dataset.index!);
    if (!response.ok) throw Error(`The search index returned ${response.status}`);
    entries = ((await response.json()) as Entry[]).map((entry) => ({ entry, text: `${entry[0]} ${entry[1]} ${entry[2]} ${entry[7] ?? ""}`.toLowerCase() }));
    index = "ready";
  } catch (error) {
    index = "failed";
    throw error;
  }
}

export async function open() {
  finder ??= build();
  const { d, draw } = finder;
  if (!d.open) d.showModal();
  const waiting = index === "missing" || index === "failed" ? load() : undefined;
  draw();
  if (!waiting) return;
  try {
    await waiting;
  } finally {
    draw();
  }
}
