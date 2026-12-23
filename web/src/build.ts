/** Build a fresh private site. Existing builds and their contents stay untouched. */
import { existsSync, lstatSync, mkdirSync, readFileSync, readdirSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { assetHash as hash, checkLocalPolicy, denyDistribution, freshOutput, sealSite, webRoot as root } from "./distribution";
import { geoAlbersUsa } from "d3-geo";
import { commandItems, refusalItems } from "./chapters/agents";
import { actViews, lockViews } from "./chapters/boundary";
import { census } from "./data";
import type { Counties } from "./figures/_counties";
import type { Entry } from "./figures/_find";
import { packed, twinFile } from "./nation";
import { seasons } from "./chapters/atlas";
import { disasters } from "./chapters/twin";
import { chapters, home, homeNav } from "./home";
import { moduleBytes, modules } from "./kernel";
import { origin, shell, type Shell } from "./layout";
import { icon, introduced } from "./parts";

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
function hashed(name: string, data: string | Uint8Array, type = "json") {
  const path = `/data/${name}.${hash(data)}.${type}`;
  emit(path, data);
  return path;
}

/* ---------- Data the figures fetch ---------- */
const column = (name: string) => {
  const i = census.fields.indexOf(name);
  if (i < 0) throw Error(`counties.json has no ${name}`);
  return census.counties.map((c) => c[i]!);
};
const projection = geoAlbersUsa().scale(1000).translate([0, 0]);
const points = census.counties.map((_, i) => {
  const [lat, lon] = [column("lat")[i] as number, column("lon")[i] as number];
  const p = projection([lon, lat]);
  if (!p) throw Error(`${column("name")[i]} is off the map`);
  return p;
});
const [xs, ys] = [points.map((p) => p[0]), points.map((p) => p[1])];
const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
const unit = (v: number) => Math.round((v / (x1 - x0)) * 1e4) / 1e4;
const deaths = [2021, 2022, 2023, 2024, 2025].map((y) => column(`deaths${y}`) as number[]);
const countyFile: Counties = {
  height: unit(y1 - y0),
  names: column("name") as string[],
  states: column("state") as string[],
  x: xs.map((x) => unit(x - x0)),
  y: ys.map((y) => unit(y - y0)),
  pop: column("pop2025") as number[],
  deaths: census.counties.flatMap((_, i) => deaths.map((d) => d[i]!)),
  seasons,
};
const countiesUrl = hashed("counties", JSON.stringify(countyFile));
const refusalsUrl = hashed("refusals", JSON.stringify(refusalItems));
const verbsUrl = hashed("commands", JSON.stringify(commandItems));
// The national twin: its packed network, and the outline and county centers drawn with it.
const twinUrl = hashed("twin", JSON.stringify(twinFile(hashed("twin", packed, "bin"))));
const body = home({ refusals: refusalsUrl, verbs: verbsUrl, twin: twinUrl });
const index: Entry[] = [
  ...chapters.flatMap((c): Entry[] => [
    ["Chapter", c.label, c.title.replaceAll("*", ""), c.id, `#${c.id}`],
    ...c.sections.map(([id, label]): Entry => {
      const [heading, intro] = introduced.get(id) ?? [];
      if (!heading) throw Error(`#${id} has no section`);
      return ["Section", label, heading, c.id, `#${id}`, undefined, undefined, `${c.label} ${intro}`];
    }),
  ]),
  ...disasters.map(([mode, name, what]): Entry => ["Disaster", name, what, "twin", "#lab", "lab", mode]),
  ...actViews.map((a): Entry => ["Act", a.name, a.what, "boundary", "#acts", "acts", a.id]),
  ...lockViews.map((l): Entry => ["Interlock", l.text, `Refusal ${l.code}`, "boundary", "#locks", "locks", l.id]),
  ...commandItems.map(([name, summary]): Entry => ["Command", name, summary, "agents", "#commands", "verbs", name]),
  ...refusalItems.map(([code, name, , hint]): Entry => ["Refusal", `${code} ${name}`, hint, "agents", "#refusals", "refusals", String(code)]),
];
const indexUrl = hashed("find", JSON.stringify(index));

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
// The practice company with its command line, the national twin and the 3D scenes each run in a worker, so none of them ever freezes the page.
const engineFiles: [name: string, path: string][] = [];
for (const name of ["worker", "twin", "stage"]) {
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
const js = `<script>document.documentElement.classList.add("js")</script>`;
const engineMeta = engineFiles.map(([name, path]) => `<meta name="wasm-${name}" content="${path}">`).join("");
const head = `${js}${engineMeta}<link rel="stylesheet" href="${homeCss}"><link rel="modulepreload" href="${client}"><script type="module" src="${client}" onerror="document.documentElement.classList.remove('js')"></script>`;
const page = (o: Omit<Shell, "version">) => emit(`${o.path}index.html`, shell({ ...o, version: asset }));
const common = { body, nav: homeNav, index: indexUrl, chapters: chapters.map((c): [string, string] => [`/${c.id}/`, c.label]) };
page({
  path: "/",
  title: "FrankenDeathcare · AI agents that can’t sign for the dead",
  share: share("home", "A small town at night with a brick funeral home, a crematory and a cemetery on the hill, beside the words: AI agents that can run a funeral company but can’t sign for the dead. 41 acts wait for a person, 360 refusals explain themselves, 331 million residents in a national twin."),
  ...common,
  head: `<link rel="preload" as="image" href="/media/scene/hero.webp" media="(min-width: 861px)"><link rel="preload" as="image" href="/media/scene/hero-tall.webp" media="(max-width: 860px)">${head}`,
});
const plain = (s: string) => s.replace(/[*`]/g, "");
for (const c of chapters) {
  // The chapter's page scrolls to it as soon as the parser has the chapter's opener whole (the anchor's place in the
  // opener moves while the opener fills in), so the first frame shows the chapter, not the top of the site; home.css
  // hides the page until then, and home.ts keeps the chapter in place as figures above it grow. The mark that shows
  // the page is set even if the scroll throws.
  const start = body.indexOf(`<section class="opener" aria-labelledby="${c.id}-title">`);
  const end = start < 0 ? -1 : body.indexOf("</section>", start);
  const opener = body.slice(start, end);
  if (end < 0 || opener.includes("<section", 1) || !opener.includes(`id="${c.id}"`) || body.split(`id="${c.id}"`).length !== 2) {
    throw new Error(`chapter ${c.id}: expected one opener section holding the chapter's anchor`);
  }
  const pin = `<script>try{if(!location.hash){history.scrollRestoration="manual";document.getElementById(${JSON.stringify(c.id)})?.scrollIntoView({block:"start",behavior:"instant"})}}finally{document.body.classList.add("at")}</script>`;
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
    description: c.blurb,
    share: share(c.id, c.alt),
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
for (const name of ["hero", "hero-tall", "bench-hoist", "bench-lift", "bench-lowering", "twin-map", ...chapters.map(c => c.id)]) {
  copyAsset("media/scene/" + name + ".webp");
}
for (const name of ["home", ...chapters.map(c => c.id)]) {
  for (const suffix of ["", "-wide"]) {
    const image = "media/share/" + name + suffix + ".jpg";
    if (existsSync(join(root, image))) copyAsset(image);
  }
}
for (const [font, pkg, file] of [
  ["serif-italic", "source-serif-4", "source-serif-4-latin-opsz-italic"],
  ["inter-latin", "inter", "inter-latin-wght-normal"],
  ["mono-latin", "jetbrains-mono", "jetbrains-mono-latin-wght-normal"],
] as const) {
  const dir = join(root, "node_modules/@fontsource-variable", pkg);
  emit(`fonts/${font}.woff2`, readFileSync(join(dir, "files", `${file}.woff2`)));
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
