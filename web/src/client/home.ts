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

// The parts of the chapters off the screen are left out of the first layout (.skim, build.ts and home.css), each at
// about a part's height, and laid out here one at a time (.whole) while the page is still, nearest the screen first.
// What the screen shows stays where it is as a part above it takes its own height.
const skim = document.documentElement.classList.contains("skim");
const parts = [...(document.querySelector("main")?.children ?? [])];
const chapter = (p: Element) => p.classList.contains("chapter");
/** The pieces laid out one at a time: each chapter's parts (its opener, its sections, its pairs of sections). */
const pieces = parts.flatMap((p) => (chapter(p) ? [...p.children].filter((c) => !c.matches("script, template, style")) : [p]));
/** Whether a chapter or a part of one is still left out of the layout (it is drawn anyway once it nears the screen). */
const skipped = (p: Element) => !p.classList.contains("whole") && (chapter(p) || !!p.parentElement?.matches(".chapter:not(.whole)"));
/** Whether an element is in a part not laid out yet. Asked where it is, the browser would lay the part out then. */
const aside = (el: Element) => skim && !!el.closest(".chapter:not(.whole) > :not(.whole)");
/** Lays out the chapters and parts among `group` not laid out yet, keeping what the screen shows in place. */
const settle = (group: Element[]) => {
  const fresh = group.filter(skipped);
  if (!fresh.length) return;
  // The piece at the top of the screen. Contained or not, every part's box is where it is laid out whole, so one
  // being laid out keeps its place: only what is below it moves.
  const shown = pieces.find((p) => p.getBoundingClientRect().bottom > 0);
  const before = shown?.getBoundingClientRect().top ?? 0;
  for (const p of fresh) p.classList.add("whole");
  for (const c of parts) if (skipped(c) && [...c.children].every((p) => !pieces.includes(p) || p.classList.contains("whole"))) c.classList.add("whole");
  // The browser keeps it in place itself (overflow-anchor, which .skim waits for) to within a pixel: scrolled by what is
  // left, the page lands on a whole pixel and the browser takes it back the next frame, and what the screen shows
  // shook by a pixel as parts above a chapter's own page came in. What is left of a pixel or more, the page scrolls.
  const moved = (shown?.getBoundingClientRect().top ?? 0) - before;
  if (Math.abs(moved) >= 1) scrollBy({ top: moved, behavior: "instant" });
};
if (skim) {
  const gap = (p: Element) => {
    const r = p.getBoundingClientRect();
    return r.bottom < 0 ? -r.bottom : Math.max(0, r.top - innerHeight);
  };
  // An observer sees nothing in a part not laid out yet until the browser draws the part, a screen and a half away, and
  // the figures are looked for from 1800 px (above): a figure there was seen 240 px later, and while the reader paused
  // it started that much later. A part holding one is laid out first while it is within that reach, the nearest first:
  // after a jump, those near where the reader was can wait.
  const wanted = new Set<Element>();
  const ahead = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (e.isIntersecting && skipped(e.target)) wanted.add(e.target);
        else wanted.delete(e.target);
        if (!skipped(e.target)) ahead.unobserve(e.target);
      }
    },
    { rootMargin: "1800px 0px" },
  );
  for (const p of pieces) if (skipped(p) && p.querySelector("[data-fig]")) ahead.observe(p);
  const lay = () => {
    const left = pieces.filter(skipped);
    if (!left.length) {
      ahead.disconnect();
      return;
    }
    if (performance.now() - scrolled < 150) {
      setTimeout(lay, 150);
      return;
    }
    // A busy page delivers its scroll events late: the frame decides, and the part is laid out just after it.
    requestAnimationFrame(() => {
      if (performance.now() - scrolled < 150) {
        setTimeout(lay, 150);
        return;
      }
      setTimeout(() => {
        const within = left.filter((p) => wanted.has(p));
        settle([(within.length ? within : left).reduce((a, b) => (gap(b) < gap(a) ? b : a))]);
        requestIdleCallback(lay, { timeout: 500 });
      }, 0);
    });
  };
  requestAnimationFrame(() => setTimeout(lay, 0));
}
/** Lays out the chapters a link's move goes past and the one it leads into, and the one after, before the browser
 *  works out where the move ends: a chapter coming in at its own height on the way would move the place it leads to. A
 *  jump (reduced motion) goes past nothing. */
const pave = (target: Element) => {
  if (!skim) return;
  const there = parts.findIndex((p) => p.contains(target));
  if (there < 0) return;
  const here = parts.findIndex((p) => p.getBoundingClientRect().bottom > 0);
  const jump = matchMedia("(prefers-reduced-motion: reduce)").matches || here < 0;
  const [from, to] = jump ? [there, there + 1] : [Math.min(here, there), Math.max(here, there + 1)];
  settle(parts.slice(from, to + 1));
  // The browser draws a part not laid out yet once it is within a screen and a half, so the parts above these that the
  // page's last screen reaches are laid out now too, nearest first. Drawn on the way in at their own height, they moved
  // the page under the move, which still ended where it had been aimed: from /inside/ up to #custody on a desktop, the
  // chapter came to rest 82 px below its place.
  const first = parts[from];
  if (!first) return;
  let reach = target.getBoundingClientRect().top - first.getBoundingClientRect().top;
  for (const piece of pieces.slice(0, Math.max(0, pieces.findIndex((p) => first.contains(p)))).reverse()) {
    if (reach >= innerHeight * 1.6) break;
    settle([piece]);
    reach += piece.getBoundingClientRect().height;
  }
};

// Entrances come in as they reach the screen, watched from the page's head (build.ts) since before the page was parsed.
// A link within the page glides there (site.css), half a second past chapters still waiting for their entrances, and
// arrived with the place it leads to still hidden, coming in for most of a second after; on a busy phone the screen
// stayed nearly black meanwhile. So all the glide passes and a screen and a bit of the place it leads to start their
// entrances as the link is followed, and have come in by the time the page gets there. That paints them all at once:
// following the menu's link to the custody chapter on a desktop slowed four times, the glide's first frame took 173 ms,
// 131 of them painting, where it had taken 56 ms. Shown a few a frame as the glide neared
// them instead, they fell behind the glide on a phone slowed four times, which showed the empty page for a third of a
// second; shown at once without fading, they were not painted yet where the glide got to. A mouse's press comes a
// tenth of a second or so before its click, so their entrances start on the press, and the painting is done by the
// time the page moves. So does a finger's in the menu (.menu nav), where it comes down to choose: anywhere else a finger
// that comes down on a link, a chapter card above all, may be starting to scroll, and waits for its tap.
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
    if (aside(img) || !img.getBoundingClientRect().width || !within(img, top, top + innerHeight * 1.25)) continue;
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
/** Starts the entrances on the way to the place a link leads to, and in its first screen and a quarter. */
const entrances = (target: Element) => {
  const top = target.getBoundingClientRect().top;
  const end = top + innerHeight * 1.25;
  for (const el of document.querySelectorAll(".reveal:not(.seen)")) if (!aside(el) && within(el, Math.min(0, top), Math.max(innerHeight, end))) el.classList.add("seen");
};
/** A press or click that will move this page: not one opening the link in another tab or window. */
const plain = (event: MouseEvent) => event.button === 0 && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey;
addEventListener("pointerdown", (event: PointerEvent) => {
  const chosen = event.pointerType === "mouse" || (event.target as Element | null)?.closest?.(".menu nav");
  const target = chosen && plain(event) ? destination(event) : null;
  if (!target) return;
  pave(target);
  entrances(target);
  prepare(target);
});
addEventListener("click", (event: MouseEvent) => {
  // Not one handled already either. Entrances a press has started are passed over here.
  if (event.defaultPrevented || !plain(event)) return;
  const target = destination(event);
  if (!target) return;
  pave(target);
  entrances(target);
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
