/** Builds the site into `out/`: one document per chapter address, hashed assets, and the files a crawler asks for. */
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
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

const root = resolve(import.meta.dir, "..");
// OUT_DIR lets a preview build sit beside the real one.
const out = resolve(root, process.env.OUT_DIR ?? "out");
if (!out.startsWith(root) || out === root) throw Error("OUT_DIR has to be a folder inside web/");
rmSync(out, { recursive: true, force: true });

function emit(path: string, data: string | Uint8Array) {
  const dest = join(out, path);
  mkdirSync(dirname(dest), { recursive: true });
  writeFileSync(dest, data);
}
const hash = (data: string | Uint8Array) => Bun.hash(data).toString(16).padStart(16, "0").slice(0, 10);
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
  page({
    path: `/${c.id}/`,
    title: plain(c.title).replace(/\.$/, ""),
    description: c.blurb,
    share: share(c.id, c.alt),
    ...common,
    head,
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
cpSync(join(root, "static"), out, { recursive: true, filter: (from) => !/(home|engine|figures|twin)\.css$|\.DS_Store$/.test(from) });
cpSync(join(root, "media"), join(out, "media"), { recursive: true, filter: (from) => !from.endsWith(".DS_Store") });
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
console.log(`Built ${out} with ${names.length} figures; client ${client}`);
