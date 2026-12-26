/** Build a fresh private site. Existing builds and their contents stay untouched. */
import { existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { assetHash as hash, checkLocalPolicy, denyDistribution, freshOutput, webRoot as root } from "./distribution";
import { chapters, homeNav } from "./home";
import { body, countiesUrl, emitDownloads, indexUrl } from "./site-data";
import { sealSite } from "./site-package";
import { moduleBytes, modules } from "./kernel";
import { origin, shell, type Shell } from "./layout";
import { icon } from "./parts";
import { scopeAt } from "./scope";
import { serifFont } from "./serif";

const args = process.argv.slice(2);
if (args.length && (args.length !== 1 || args[0] !== "--serve")) denyDistribution();
const registry = checkLocalPolicy();
const out = freshOutput(root, process.env.OUT_DIR);
const emitted = new Set<string>();

function emit(path: string, data: string | Uint8Array) {
  const dest = join(out, path);
  const name = relative(out, dest);
  if (!name || name.startsWith("..") || emitted.has(name)) throw Error("Unexpected output path " + path);
  mkdirSync(dirname(dest), { recursive: true });
  if (realpathSync(dirname(dest)) !== dirname(dest)) throw Error("Linked output directory");
  writeFileSync(dest, data, { flag: "wx" });
  emitted.add(name);
}

emitDownloads(emit);

/* ---------- Styles ---------- */
const css = ["home", "engine", "figures", "twin"].map((name) => readFileSync(join(root, `static/${name}.css`), "utf8")).join("\n");
const homeCss = `/home.${hash(css)}.css`;
emit(homeCss, css);
const asset = (file: string) => `${file}?v=${hash(readFileSync(join(root, "static", file)))}`;

/* ---------- Scripts ---------- */
// Every module in src/figures/ draws the figure of the same name, except lib.ts, tests and files that start with an underscore.
const figureDir = join(root, "src/figures");
const names = readdirSync(figureDir)
  .filter((f) => f.endsWith(".ts") && !f.startsWith("_") && f !== "lib.ts" && !f.endsWith(".test.ts"))
  .map((f) => f.slice(0, -3))
  .sort();
const figuresModule = `export const figures = {\n${names.map((n) => `  ${JSON.stringify(n)}: () => import(${JSON.stringify(join(figureDir, `${n}.ts`))}),`).join("\n")}\n};\n`;
const bundle = await Bun.build({
  plugins: [
    {
      name: "figures",
      setup(b) {
        b.onResolve({ filter: /^virtual:figures$/ }, () => ({ path: "virtual:figures", namespace: "figures" }));
        b.onLoad({ filter: /.*/, namespace: "figures" }, () => ({ contents: figuresModule, loader: "js" }));
      },
    },
  ],
  entrypoints: [join(root, "src/client/home.ts")],
  target: "browser",
  format: "esm",
  splitting: true,
  minify: true,
  naming: { entry: "[name]-[hash].[ext]", chunk: "[name]-[hash].[ext]" },
  define: { COUNTIES_URL: JSON.stringify(countiesUrl) },
});
if (!bundle.success) throw new AggregateError(bundle.logs, "The figures did not bundle");
let client = "";
for (const file of bundle.outputs) {
  const path = `/assets/${file.path.replace(/^\.?\//, "")}`;
  if (file.kind === "entry-point") client = path;
  emit(path, new Uint8Array(await file.arrayBuffer()));
}
// Keep the practice company, twin, 3D scenes and time-zone initialization off the UI thread.
const engineFiles: [name: string, path: string][] = [];
for (const name of ["worker", "twin", "stage", "clock"]) {
  const worker = await Bun.build({ entrypoints: [join(root, `src/client/${name}.ts`)], target: "browser", format: "esm", minify: true, naming: "[name]-[hash].[ext]" });
  if (!worker.success) throw new AggregateError(worker.logs, `The ${name} did not bundle`);
  const file = worker.outputs.find((f) => f.kind === "entry-point")!;
  const path = `/assets/${file.path.replace(/^\.?\//, "")}`;
  engineFiles.push([name, path]);
  emit(path, new Uint8Array(await file.arrayBuffer()));
}

/* ---------- The compiled Rust ---------- */
for (const name of [...modules, "works"] as const) {
  // The scene engine: web/works, packed by src/works.ts.
  const bytes = name === "works" ? readFileSync(join(root, "works/pkg/works.wasm")) : moduleBytes(name);
  const path = `/assets/${name}-${hash(bytes)}.wasm`;
  engineFiles.push([name, path]);
  emit(path, bytes);
}

/* ---------- Pages ---------- */
// The overview, and one page per chapter: the same document opened at that chapter, with its own
// title, description and share image (media/share/<id>.jpg and <id>-wide.jpg, from src/share.ts).
function share(name: string, alt: string): Shell["share"] {
  const file = (n: string) => {
    const path = `/media/share/${n}.jpg`;
    const disk = join(root, path);
    return existsSync(disk) ? `${path}?v=${hash(readFileSync(disk))}` : undefined;
  };
  return { src: file(name) ?? file("home") ?? "/media/share/home.jpg", wide: file(`${name}-wide`) ?? file("home-wide"), alt };
}
const js = `<script>${[
  `const R=document.documentElement;R.classList.add("js");`,
  // Chapters off the screen are left out of the first layout (.skim, home.css) and laid out one by one once the page
  // is shown (home.ts). Laid out whole first, the home page painted nothing for 3.8 s on a phone slowed four times;
  // skimmed, it painted at 1.6 s. Only on a fresh visit: a reload or a return puts the page back where it was, which
  // needs every chapter at its own height. Only where the browser keeps what is on the screen in place when a part of
  // the page above it changes height (overflow-anchor): elsewhere a chapter above would jump the page as it came in.
  `{const n=performance.getEntriesByType&&performance.getEntriesByType("navigation")[0];`,
  `if(window.CSS&&CSS.supports("content-visibility","auto")&&CSS.supports("overflow-anchor","auto")&&(!n||n.type==="navigate"))R.classList.add("skim")}`,
  // A reload or a return puts the page back where the reader was, and the browser glides there too (site.css). On a
  // phone, reloaded at the waiting chapter, the page showed its top and then glided 38,000 px down through all the
  // chapters above, starting once the page had loaded or seconds later, and in 8 reloads of 8 it ended at the top or
  // hundreds of pixels away. Put back at once (.returned), it was in place in all 8 before the page was parsed. Links
  // need a press or a key to follow, and the page glides again from the first one.
  `{const n=performance.getEntriesByType&&performance.getEntriesByType("navigation")[0];if(n&&n.type!=="navigate"){`,
  `R.classList.add("returned");const g=()=>R.classList.remove("returned");`,
  `for(const k of["pointerdown","keydown"])addEventListener(k,g,{capture:true,once:true})}}`,
  // A link to a place in the page followed from elsewhere (/#custody, as the address reads after the chapter menu is
  // used) opens the page there. The browser moves there itself as soon as it has the place, gliding (site.css): on a
  // phone slowed four times the top of the site showed for three seconds, then the page glided 24,000 px down to the
  // custody chapter. Until the parser is past the place's section the page shows nothing under the header (home.css),
  // then it jumps there, and until the page has loaded the browser's own moves are jumps too. A reload or a return
  // leaves the page to the browser, which puts it back where the reader was.
  `{const h=location.hash.slice(1),n=performance.getEntriesByType&&performance.getEntriesByType("navigation")[0];`,
  `if(h&&(!n||n.type==="navigate")){let id="",gone=false;try{id=decodeURIComponent(h)}catch(e){}`,
  `R.classList.add("going","arriving");addEventListener("load",()=>R.classList.remove("arriving"));`,
  // A chapter's picture is asked for from here, first, as on the chapter's own page. Left to its lazy loading, it was
  // asked for only once the page was there: on a phone slowed four times it came 0.8 s after the chapter's words.
  `if(${JSON.stringify(chapters.map((c) => c.id))}.includes(id)){const l=document.createElement("link");l.rel="preload";l.as="image";l.href="/media/scene/"+id+".webp";l.fetchPriority="high";document.head.append(l)}`,
  `const go=()=>{if(gone)return;const t=document.getElementById(id),parsed=document.readyState!=="loading";`,
  `if(!parsed&&!(t&&(t.closest("section")||t).nextElementSibling)){requestAnimationFrame(go);return}`,
  `gone=true;try{if(t){t.closest(".chapter")?.classList.add("whole");t.scrollIntoView({block:"start",behavior:"instant"});document.dispatchEvent(new Event("landed"))}}finally{R.classList.remove("going")}};`,
  `requestAnimationFrame(go);document.addEventListener("DOMContentLoaded",go)}}`,
  // Entrances (.reveal, home.css) come in as they reach the screen. They are watched from here, as the parser adds
  // them, a frame at a time until the page is parsed: watched from home.ts, a module that runs once the whole page is
  // parsed, a reader who scrolled in the first seconds on a phone slowed four times found the screen empty for four
  // seconds. Nothing counts as on screen until the page is shown where it opens: at a chapter, on its own page (the
  // script after its opener), or at the place a link leads to. The script that moves the page there says so (landed),
  // and the entrances on the screen start then: left to the watching, which takes three frames far apart while the
  // parser works, a chapter page's headline came in a third to most of a second after its picture on a phone slowed
  // four times. The move has just worked out their styles, hidden, so they still fade in from the first frame. A
  // part of a chapter not laid out yet is passed over: asked where its entrances are, the browser would lay it out then.
  `if(window.IntersectionObserver){const io=new IntersectionObserver(es=>{for(const e of es)if(e.isIntersecting){io.unobserve(e.target);e.target.classList.add("seen")}},{rootMargin:"0px 0px -6% 0px",threshold:.02}),watched=new WeakSet,`,
  `look=()=>{const b=document.body;if(!b||R.classList.contains("going")||b.dataset.start&&!b.classList.contains("at"))return;for(const el of document.getElementsByClassName("reveal"))if(!watched.has(el)){watched.add(el);io.observe(el)}},`,
  `loop=()=>{look();if(document.readyState==="loading")requestAnimationFrame(loop)};requestAnimationFrame(loop);document.addEventListener("DOMContentLoaded",look);`,
  `document.addEventListener("landed",()=>{const s=R.classList.contains("skim");for(const el of document.getElementsByClassName("reveal")){if(s&&el.closest(".chapter:not(.whole)>:not(.whole)"))continue;const r=el.getBoundingClientRect();if(r.height&&r.bottom>0&&r.top<innerHeight*.94)el.classList.add("seen")}})}`,
].join("")}</script>`;
const engineMeta = engineFiles.map(([name, path]) => `<meta name="wasm-${name}" content="${path}">`).join("");
const head = `${js}${engineMeta}<link rel="stylesheet" href="${homeCss}"><link rel="modulepreload" href="${client}"><script type="module" src="${client}" onerror="document.documentElement.classList.remove('js')"></script>`;
const page = (o: Omit<Shell, "version">) => emit(`${o.path}index.html`, shell({ ...o, version: asset }));
const common = { body, nav: homeNav, index: indexUrl, chapters: chapters.map((c): [string, string] => [`/${c.id}/`, c.label]) };
page({
  path: "/",
  title: "FrankenDeathcare · A funeral company you can rehearse",
  share: share("home", "A funeral home at night. Scripted Sim practice and a separate model of US residents at census tract centers."),
  ...common,
  head: `<link rel="preload" as="image" href="/media/scene/hero.webp" media="(min-width: 861px)"><link rel="preload" as="image" href="/media/scene/hero-tall.webp" media="(max-width: 860px)">${head}`,
});
const plain = (s: string) => s.replace(/[*`]/g, "");
for (const c of chapters) {
  // The chapter's page scrolls to it as soon as the parser has the chapter's opener whole (the anchor's place in the
  // opener moves while the opener fills in), so the first frame shows the chapter, not the top of the site; home.css
  // hides the page until then, and home.ts keeps the chapter in place as figures above it grow. The mark that shows
  // the page is set even if the scroll throws. The last part of the chapter above is laid out before the scroll too:
  // it is in reach of the screen, so the browser draws it at once, and drawn after the scroll at its own height (379 px
  // short of a part's height above /inside/ on a desktop) it moved the chapter before the first paint, a layout shift
  // of 0.25. Laid out first, it is already at its own height when the page scrolls.
  const start = body.indexOf(`<section class="opener" aria-labelledby="${c.id}-title">`);
  const end = start < 0 ? -1 : body.indexOf("</section>", start);
  const opener = body.slice(start, end);
  if (end < 0 || opener.includes("<section", 1) || !opener.includes(`id="${c.id}"`) || body.split(`id="${c.id}"`).length !== 2) {
    throw new Error(`chapter ${c.id}: expected one opener section holding the chapter's anchor`);
  }
  const pin = `<script>try{if(!location.hash){history.scrollRestoration="manual";const t=document.getElementById(${JSON.stringify(c.id)});if(t){const ch=t.closest(".chapter");if(ch){ch.classList.add("whole");const b=ch.previousElementSibling;let p=b&&b.matches(".chapter")?b.lastElementChild:null;while(p&&p.matches("script,template,style"))p=p.previousElementSibling;p?.classList.add("whole")}t.scrollIntoView({block:"start",behavior:"instant"});document.dispatchEvent(new Event("landed"))}}}finally{document.body.classList.add("at")}</script>`;
  // The first picture the reader sees here is the chapter's own, not the opening scene's still far above it: that one
  // is fetched first and at once, the still after it (still eagerly, so scrolling up never finds the scene blank).
  const art = `/media/scene/${c.id}.webp`;
  const above = body.slice(0, start);
  if (!opener.includes(`<img src="${art}"`) || opener.split(` loading="lazy"`).length !== 2 || above.split(` fetchpriority="high"`).length !== 2) {
    throw new Error(`chapter ${c.id}: expected the opener's lazy ${art} and one high-priority picture above it`);
  }
  page({
    path: `/${c.id}/`,
    title: plain(c.title).replace(/\.$/, ""),
    description: `${scopeAt(c.id)}. ${c.blurb}`,
    share: share(c.id, `${scopeAt(c.id)}. ${c.alt}`),
    ...common,
    body:
      above.replace(` fetchpriority="high"`, ` fetchpriority="low"`) +
      opener.replace(` loading="lazy"`, ` fetchpriority="high"`) +
      body.slice(end, end + "</section>".length) +
      pin +
      body.slice(end + "</section>".length),
    head: `<link rel="preload" as="image" href="${art}" fetchpriority="high">${head}`,
    start: c.id,
  });
}
emit(
  "404.html",
  shell({
    path: "/404/",
    title: "Page not found",
    share: share("home", "FrankenDeathcare"),
    body: `<section class="missing"><div class="wrap"><h1 class="d2">There is no record of <em class="g">this page</em>.</h1><p class="lede">The address may have changed, or it was never here.</p><div class="cta"><a class="btn go" href="/">Go to the overview${icon("right")}</a></div></div></section>`,
    head: `${js}<link rel="stylesheet" href="${homeCss}">`,
    solid: true,
    version: asset,
  }),
);

/* ---------- Files ---------- */
// Copy only the named assets. A local research file placed next to one of them
// must never join the package through a recursive directory copy.
function copyAsset(source: string, target = source) {
  const file = join(root, source);
  if (!lstatSync(file).isFile() || realpathSync(file) !== file) throw Error("Invalid site asset " + source);
  emit(target, readFileSync(file));
}
for (const name of ["site.js", "site.css", "icon.svg"]) copyAsset("static/" + name, name);
for (const name of ["hero", "hero-tall", "bench-hoist", "bench-lift", "bench-lowering", "bench-hoist-square", "bench-lift-square", "bench-lowering-square", "twin-map", ...chapters.map(c => c.id)]) {
  copyAsset("media/scene/" + name + ".webp");
}
for (const name of ["home", ...chapters.map(c => c.id)]) {
  for (const suffix of ["", "-wide"]) {
    const image = "media/share/" + name + suffix + ".jpg";
    if (existsSync(join(root, image))) copyAsset(image);
  }
}
// The serif draws only the green headline words, so it ships as a subset of its latin file (tools/serif.py).
for (const [font, pkg, file] of [
  ["serif-italic", "source-serif-4", serifFont],
  ["inter-latin", "inter", "files/inter-latin-wght-normal.woff2"],
  ["mono-latin", "jetbrains-mono", "files/jetbrains-mono-latin-wght-normal.woff2"],
] as const) {
  const dir = join(root, "node_modules/@fontsource-variable", pkg);
  emit(`fonts/${font}.woff2`, readFileSync(file === serifFont ? join(root, file) : join(dir, file)));
  emit(`fonts/${pkg}-license.txt`, readFileSync(join(dir, "LICENSE")));
}
emit(
  "sitemap.xml",
  `<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${["/", ...chapters.map((c) => `/${c.id}/`)].map((p) => `<url><loc>${origin}${p}</loc></url>`).join("")}</urlset>`,
);
emit("robots.txt", `User-agent: *\nAllow: /\nSitemap: ${origin}/sitemap.xml\n`);
emit(
  "_headers",
  `/*\n  X-Content-Type-Options: nosniff\n  Referrer-Policy: strict-origin-when-cross-origin\n  X-Frame-Options: DENY\n${["/assets/*", "/fonts/*", "/data/*", "/home.*"].map((p) => `${p}\n  Cache-Control: public, max-age=31536000, immutable\n`).join("")}/assets/*.wasm\n  Content-Type: application/wasm\n`,
);
process.env.OUT_DIR = out;
await import("./check");
if (checkLocalPolicy() !== registry) throw Error("Distribution scope changed during the build");
sealSite(root, out, emitted);
console.log(`Built ${out} with ${names.length} figures and client ${client}`);
if (args[0] === "--serve") {
  const server = (await import("./serve")).serve(out, Number(process.env.PORT ?? 8788));
  console.log(`Serving ${out} at http://127.0.0.1:${server.port}/`);
}
