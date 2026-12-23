const bar = document.querySelector(".progress i");
let queued = 0;
function scrolled() {
  queued = 0;
  document.body.classList.toggle("scrolled", scrollY > 24);
  const room = document.documentElement.scrollHeight - innerHeight;
  if (bar) bar.style.transform = `scaleX(${room > 0 ? Math.min(1, scrollY / room) : 0})`;
}
addEventListener("scroll", () => (queued ||= requestAnimationFrame(scrolled)), { passive: true });
// The page's height is read in the first frame, before it paints, not while this script runs: a read here laid the
// whole page out once more, before the first paint, whenever a font had come in since the last layout.
queued = requestAnimationFrame(scrolled);

const menu = document.querySelector(".menu");
if (menu) {
  addEventListener("click", (event) => {
    if (menu.open && (!menu.contains(event.target) || event.target.closest("a"))) menu.open = false;
  });
  addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || !menu.open) return;
    menu.open = false;
    menu.querySelector("summary").focus();
  });
}
