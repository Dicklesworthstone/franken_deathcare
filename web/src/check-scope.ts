/** The private build is also the input to the offline demo replay. Check
 * the actual documents, asset references and finder data after packaging. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { assetHash, kernels, moduleName, webRoot } from "./distribution";
import { dataName } from "./site-package";
import type { Entry } from "./figures/_find";
import type { TwinFile } from "./figures/_twin";
import { escape, origin } from "./layout";
import { compareNetworks, studyDate } from "./proximity";
import { chaptersByScope, overview, scopeAt, scopes, searchEntry } from "./scope";

const chapters = Object.keys(chaptersByScope).filter((id) => id !== "home");
const routes = ["index.html", ...chapters.map((id) => id + "/index.html"), "404.html"];
const expectedFigures = ["night", "lights", ...Object.keys(scopes)].sort();
const moduleLabels = [...kernels, "worker", "twin", "stage"];
const demoOnly = [
  /\b(?:ai |autonomous )?agents? (?:can |now |already )?(?:runs?|operates?|manages?|drives?) (?:a |the |your )?(?:whole |full |live )?(?:funeral|company|vans|coolers|crematory)\b/i,
  /\b(?:operational (?:proof|evidence|company)|production[- ]ready|legally authori[sz]ed (?:release|signature)|measured (?:agent )?advantage)\b/i,
  /\b(?:live (?:national twin|operations|deployment)|(?:native|real) deployment (?:is )?(?:available|verified|enabled)|independent os isolation (?:is )?(?:available|verified))\b/i,
  /\b(?:full block.group network|Canadian (?:coverage|simulation)) (?:runs|available|in this tab)\b/i,
];

function checkCopy(text: string) {
  const visible = text.replace(/&(?:nbsp|#160);/gi, " ").replace(/\s+/g, " ");
  for (const pattern of demoOnly) {
    const claim = visible.match(pattern);
    if (claim) throw Error("Unsupported operating claim in local demo — " + claim[0]);
  }
}

export function checkRoutes(pages: string[], sitemap: string) {
  assert.deepEqual([...pages].sort(), [...routes].sort(), "Missing or hidden page");
  const listed = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => m[1]!);
  assert.deepEqual(listed.sort(), [origin + "/", ...chapters.map((id) => `${origin}/${id}/`)].sort(), "Unexpected sitemap route");
}

export function checkFinder(rows: Entry[], home: string) {
  const anchors = new Set([...home.matchAll(/<section class="sec (?:wide|half|split|flip)" id="([^"]+)"/g)].map((m) => m[1]!));
  const destinations = new Set([...anchors, ...chapters]);
  const expected = new Set(chapters);
  for (const row of rows) {
    const [kind, , detail, chapter, to, figure] = row;
    const target = to.slice(1);
    assert(to.startsWith("#") && destinations.has(target) && chapters.includes(chapter), "Hidden search destination");
    if (kind === "Chapter") assert(expected.delete(target) && target === chapter, "Duplicate or incorrect chapter result");
    if (kind === "Section") assert(anchors.delete(target), "Duplicate or incorrect section result");
    if (figure) assert(Object.hasOwn(scopes, figure), "Search points to an absent capability");
    const prefix = searchEntry([kind, "", "", chapter, to])[2];
    assert(detail.startsWith(prefix) && detail.length > prefix.length, `Missing scope on ${to} result`);
    checkCopy(row.filter(Boolean).join(" "));
  }
  assert.equal(expected.size + anchors.size, 0, "Incomplete search index");
}

/** All entry documents share a body. A deep link needs exactly the same
 * qualifiers and working interactive targets as the overview. */
export function checkPage(id: string, html: string) {
  assert(Object.hasOwn(chaptersByScope, id));
  const markup = html.replace(/<script\b[^>]*>[\s\S]*?<\/script>/gi, "");
  checkCopy(markup.replace(/<[^>]*>/g, " "));
  for (const [, value] of markup.matchAll(/\s(?:content|aria-label|alt|title)="([^"]*)"/gi)) checkCopy(value!);
  const figures = [...markup.matchAll(/\sdata-fig="([^"]+)"/g)].map((m) => m[1]!);
  assert.deepEqual(figures.sort(), expectedFigures, "Missing or unreviewed demo");
  for (const key of [...Object.keys(chaptersByScope), ...Object.keys(scopes)]) {
    const badge = `<span data-scope="${key}">${escape(scopeAt(key))}</span>`;
    if (markup.split(badge).length !== 2) throw Error(`Missing, hidden or ambiguous scope for ${key}`);
  }
  const start = markup.match(/<body [^>]*data-start="([^"]+)"/)?.[1];
  assert.equal(start, id === "home" ? undefined : id, "Wrong entry chapter");
  const prefix = id === "home" ? escape(overview) : scopeAt(id) + ". ";
  for (const name of ["description", "og:description", "twitter:description"]) {
    assert(markup.includes(`"${name}" content="${prefix}`), `Missing scope for ${name}`);
  }
  for (const key of ["og:image:alt", "twitter:image:alt"]) {
    const alt = id === "home" ? "A funeral home at night. Scripted Sim practice" : prefix;
    assert(markup.includes(`"${key}" content="${alt}`), `Missing scope for ${key}`);
  }
  for (const required of [
    "scripted human decision", "no legal authority", "autonomous agents are research goals",
    "precomputed road totals", "operating-system isolation", "Reload to start over",
    "rounded listing cells", "Funeral demand is outside this model", "licensed capacity",
    "Restarting the shift", "separate state", "historical figures only",
  ]) assert(markup.includes(required), "Missing demo qualification — " + required);
  assert(markup.includes(`data-study="${studyDate}"`), "Wrong study date");
  assert(markup.includes('data-compare="21"'), "January 22 selector missing");
  for (const move of ["cool-1004", "release-1001", "countersign-1005"]) {
    assert(markup.includes(`data-move="${move}"`), "Missing practice move " + move);
  }
  assert(markup.includes("data-restart") && markup.includes('data-run="ops capacity show --site S-10"'), "Practice controls missing");
}

export function checkSiteScope(out: string, paths: string[]) {
  const files = new Set(paths);
  const read = (path: string) => {
    assert(files.has(path) && !path.split("/").some((part) => part.startsWith(".")), "Unknown asset " + path);
    return readFileSync(join(out, path));
  };
  const doc = (path: string) => read(path).toString("utf8");
  checkRoutes(paths.filter((file) => file.endsWith(".html")), doc("sitemap.xml"));
  const home = doc("index.html");
  const data = (name: string) => {
    const path = paths.find((p) => p.startsWith("data/" + name.split(".")[0] + ".") && p.endsWith("." + name.split(".")[1]));
    assert(path, "Missing " + name);
    const bytes = read(path);
    assert.equal(dataName(webRoot, path, bytes), name);
    return { path: "/" + path, bytes };
  };
  const finder = data("find.json");
  const entries: Entry[] = JSON.parse(finder.bytes.toString());
  checkFinder(entries, home);
  const index = data("twin.json");
  const network: TwinFile = JSON.parse(index.bytes.toString());
  const packed = data("twin.bin");
  assert.equal(network.data, packed.path);
  const comparison = compareNetworks(packed.bytes, network.meta);
  const modules = [...home.matchAll(/<meta name="wasm-([\w-]+)" content="\/(assets\/[\w-]+\.\w+)">/g)];
  assert.deepEqual(modules.map(([, key]) => key!).sort(), [...moduleLabels].sort(), "Missing worker or WebAssembly capability");
  for (const [, key, path] of modules) {
    const bytes = read(path!);
    if (path!.endsWith(".wasm")) assert.equal(moduleName(path!, bytes), key);
    else assert(["worker", "twin", "stage"].includes(key!) && path!.startsWith("assets/" + key + "-") && bytes.length > 0);
  }
  for (const id of ["home", ...chapters]) {
    const html = id === "home" ? home : doc(id + "/index.html");
    checkPage(id, html);
    for (const [tag] of modules) assert(html.includes(tag), `${id} does not use the packaged worker or module`);
    assert(html.includes(`data-index="${finder.path}"`) && html.includes(`data-twin="${index.path}"`), "Stale map or finder");
    for (const [key, suffix] of [["og", ""], ["twitter", "-wide"]] as const) {
      const path = `media/share/${id}${suffix}.jpg`;
      const version = assetHash(read(path));
      assert(html.includes(`"${key}:image" content="${origin}/${path}?v=${version}"`), "Stale card for " + id);
    }
    for (const [name, row] of [["tract", comparison.tract], ["block", comparison.fine]] as const) {
      const markup = html.split(`<tr data-network="${name}">`)[1]?.split("</tr>")[0];
      const values = [row.outside, row.best].map((n) => `<td>${n.toLocaleString("en-US")}</td>`).join("");
      assert(markup?.includes(values), `${id} reports another network's results for ${name}`);
    }
  }
  return { comparison, network, packed: packed.bytes, home, entries };
}
