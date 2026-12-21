/** The page's behaviour: entrances, the chapter marker, and figures that load as they come near. */

import { figures } from "virtual:figures";

// A chapter's own page (/custody/ and so on) is the whole site, opened at that chapter. Figures above
// it load meanwhile, so the chapter is held in place until the reader moves, or for a few seconds.
const opening = document.body.dataset.start;
if (opening && !location.hash) {
  const target = document.getElementById(opening);
  if (target) {
    if ("scrollRestoration" in history) history.scrollRestoration = "manual";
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
const near = new IntersectionObserver(
  (entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      near.unobserve(e.target);
      void mount(e.target as HTMLElement);
    }
  },
  { rootMargin: "900px 0px" },
);
for (const el of document.querySelectorAll<HTMLElement>("[data-fig]")) near.observe(el);

const shown = new IntersectionObserver(
  (entries) => {
    for (const e of entries) {
      if (!e.isIntersecting) continue;
      shown.unobserve(e.target);
      e.target.classList.add("seen");
    }
  },
  { rootMargin: "0px 0px -6% 0px", threshold: 0.02 },
);
for (const el of document.querySelectorAll(".reveal")) shown.observe(el);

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
spy();
