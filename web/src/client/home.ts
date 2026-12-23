/** The page's behaviour: entrances along a link's glide, the chapter marker, and figures that load as they come near. */

import { figures } from "virtual:figures";

// A chapter's own page (/custody/ and so on) is the whole site, opened at that chapter, and a link to a place in the
// page followed from elsewhere (/#lab) opens the page at that place (build.ts). Figures above it load meanwhile, so the
// place is held until the reader moves, or for a few seconds. A reload or a return with a place in the address is left
// where the browser puts it back.
const opening = document.body.dataset.start;
// The page's own script at the chapter shows the page (build.ts); this is the backstop if it never ran.
document.body.classList.add("at");
const arrived = (performance.getEntriesByType("navigation")[0] as PerformanceNavigationTiming | undefined)?.type ?? "navigate";
const place = (): HTMLElement | null => {
  if (!location.hash) return opening ? document.getElementById(opening) : null;
  if (arrived !== "navigate") return null;
  try {
    return document.getElementById(decodeURIComponent(location.hash.slice(1)));
  } catch {
    return null;
  }
};
{
  const target = place();
  if (target) {
    if (!location.hash && "scrollRestoration" in history) history.scrollRestoration = "manual";
    let held = true;
    const pin = () => held && target.scrollIntoView({ block: "start", behavior: "instant" });
    const grown = new ResizeObserver(pin);
    const release = () => {
      held = false;
      grown.disconnect();
    };
    for (const kind of ["wheel", "touchstart", "keydown", "pointerdown"]) addEventListener(kind, release, { once: true, passive: true });
    setTimeout(release, 5000);
    requestAnimationFrame(pin);
    grown.observe(document.querySelector("main") ?? document.body);
  }
}

async function mount(el: HTMLElement) {
  // A figure with nothing to operate has no script.
  const load = figures[el.dataset.fig!];
  try {
    await (await load?.())?.default(el);
    el.dataset.ready = "";
  } catch (error) {
    console.error(`Figure ${el.dataset.fig} did not start`, error);
    const note = document.createElement("p");
    note.className = "failed";
    note.textContent = "The controls here didn’t load. Reloading the page usually brings them back.";
    (el.querySelector(".fig-body") ?? el).append(note);
  }
}
// Starting a figure can hold the page for a tenth of a second, which in the middle of a scroll is a stutter. A
// figure within two screens starts while the reader pauses; one within a screen starts at once, as it always did.
// Figures waiting together start a moment apart, so their work never piles into one long stall.
let scrolled = 0;
addEventListener("scroll", () => (scrolled = performance.now()), { passive: true });
const waiting = new Set<HTMLElement>();
const started = new WeakSet<HTMLElement>();
let next = 0;
const start = (el: HTMLElement) => {
  waiting.delete(el);
  if (started.has(el)) return;
  started.add(el);
  near.unobserve(el);
  close.unobserve(el);
  void mount(el);
};
const pump = () => {
  next = 0;
  const [first] = waiting;
  if (!first) return;
  const still = performance.now() - scrolled;
  if (still < 150) {
    next = window.setTimeout(pump, 150 - still);
    return;
  }
  // A busy page delivers its scroll events late, and this timer can run before them: the frame decides, as its scroll
  // events come before its animation callbacks.
  next = requestAnimationFrame(() => {
    next = 0;
    if (performance.now() - scrolled < 150) {
      next = window.setTimeout(pump, 150);
      return;
    }
    // The figure may have come close and started while this frame was coming.
    const [ready] = waiting;
    if (!ready) return;
    start(ready);
    if (waiting.size) next = window.setTimeout(pump, 60);
  });
};
const near = new IntersectionObserver(
  (entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      waiting.add(e.target as HTMLElement);
      next ||= window.setTimeout(pump, 0);
    }
  },
  { rootMargin: "1800px 0px" },
);
const close = new IntersectionObserver(
  (entries) => {
    for (const e of entries) if (e.isIntersecting) start(e.target as HTMLElement);
  },
  { rootMargin: "900px 0px" },
);
for (const el of document.querySelectorAll<HTMLElement>("[data-fig]")) {
  near.observe(el);
  close.observe(el);
}

// Entrances come in as they reach the screen, watched from the page's head (build.ts) since before the page was parsed.
// A link within the page glides there (site.css), half a second past chapters still waiting for their entrances, and
// arrived with the place it leads to still hidden, coming in for most of a second after; on a busy phone the screen
// stayed nearly black meanwhile. As the link is followed, a screen and a bit of the place it leads to start their
// entrances, so they have come in by the time the page gets there, and the ones on the way are shown as the glide
// nears them, at once (home.css), a few a frame. Shown all at once as the link was followed, they were repainted in one
// frame: on a desktop slowed four times the glide's first frame took 173 ms, 131 of them painting, where it had taken
// 56 ms.
const within = (el: Element, from: number, to: number) => {
  const r = el.getBoundingClientRect();
  return r.bottom > from && r.top < to;
};
/** The place in this page a link leads to, for an event on or in the link. */
const destination = (event: Event) => {
  const link = (event.target as Element | null)?.closest?.<HTMLAnchorElement>('a[href^="#"]');
  return link && link.hash.length > 1 ? document.getElementById(link.hash.slice(1)) : null;
};
// The pictures of the place a link leads to are fetched and made ready to draw from the moment the reader points at
// the link, presses it or tabs to it. Followed at once (reduced motion), a link to the custody chapter on a phone
// slowed four times showed the chapter with an empty frame where its picture goes for 0.3 s, the picture being
// fetched and decoded only as the page got there.
const prepare = (target: Element) => {
  const top = target.getBoundingClientRect().top;
  for (const img of document.querySelectorAll("img")) {
    // A picture not laid out (in a part of the page that is hidden) has an empty box at the top of the screen.
    if (!img.getBoundingClientRect().width || !within(img, top, top + innerHeight * 1.25)) continue;
    img.loading = "eager";
    void img.decode().catch(() => {});
  }
};
let pointed: Element | null = null;
addEventListener("pointerover", (event) => {
  const target = destination(event);
  if (target && target !== pointed) prepare((pointed = target));
});
for (const kind of ["pointerdown", "focusin"]) {
  addEventListener(kind, (event) => {
    const target = destination(event);
    if (target) prepare(target);
  });
}
addEventListener("click", (event: MouseEvent) => {
  // Only a click that moves this page: not one handled already, nor one opening the link in another tab or window.
  if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  const target = destination(event);
  if (!target) return;
  const top = target.getBoundingClientRect().top;
  const end = top + innerHeight * 1.25;
  const down = top > 0;
  // The entrances on the way, by where they are in the page, nearest first.
  const way: [el: Element, from: number, to: number][] = [];
  for (const el of document.querySelectorAll(".reveal:not(.seen)")) {
    const r = el.getBoundingClientRect();
    if (r.bottom > top && r.top < end) el.classList.add("seen");
    else if (down ? r.bottom > 0 && r.top < top : r.bottom > end && r.top < innerHeight) way.push([el, r.top + scrollY, r.bottom + scrollY]);
  }
  if (!down) way.reverse();
  const until = performance.now() + 3000;
  const sweep = () => {
    // Two screens and a half ahead of the screen, in the way the page is going.
    const edge = down ? scrollY + innerHeight * 3.5 : scrollY - innerHeight * 2.5;
    while (way.length && (down ? way[0]![1] < edge : way[0]![2] > edge)) way.shift()![0].classList.add("seen", "passed");
    if (way.length && performance.now() < until) requestAnimationFrame(sweep);
  };
  sweep();
  prepare(target);
});

// The search dialog and its index load on first use.
const find = () => void import("../figures/_find").then((m) => m.open()).catch((error) => console.error("Search did not open", error));
for (const b of document.querySelectorAll("[data-find]")) b.addEventListener("click", find);
document.addEventListener("keydown", (event) => {
  const typing = (event.target as Element).closest?.("input,textarea,select,[contenteditable]");
  if ((event.key === "/" && !typing && !event.metaKey && !event.ctrlKey) || (event.key === "k" && (event.metaKey || event.ctrlKey))) {
    event.preventDefault();
    find();
  }
});

// Marks the chapter being read in the header.
const spies = [...document.querySelectorAll<HTMLElement>("[data-spy]")];
const chapters = [...document.querySelectorAll<HTMLElement>("[data-chapter]")];
const order = chapters.map((c) => c.dataset.chapter!);
let current = -2;
let queued = 0;
const spy = () => {
  queued = 0;
  const line = innerHeight * 0.42;
  const at = chapters.findLastIndex((c) => c.getBoundingClientRect().top <= line);
  if (at === current) return;
  current = at;
  for (const a of spies) {
    const i = order.indexOf(a.dataset.spy!);
    if (i === at) a.setAttribute("aria-current", "true");
    else a.removeAttribute("aria-current");
  }
};
addEventListener("scroll", () => (queued ||= requestAnimationFrame(spy)), { passive: true });
// The first mark waits for the first frame, which runs it before it paints. Measured here, it laid out the whole page
// while this script was still running, and again in the frame if a font had come in meanwhile: on a slow phone
// that held the first paint back by most of a second.
queued = requestAnimationFrame(spy);
