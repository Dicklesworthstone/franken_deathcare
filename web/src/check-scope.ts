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
const expectedScopes = [...Object.keys(chaptersByScope), ...Object.keys(scopes)].sort();
const workers = ["worker", "twin", "stage", "clock"];
const moduleLabels = [...kernels, ...workers];
const demoOnly = [
  /\b(?:clear(?:ed)?|approved|safe) to send\b/i,
  /\b(?:ai |autonomous )?agents? (?:can |now |already )?(?:runs?|operates?|manages?|drives?) (?:a |the |your )?(?:whole |full |live )?(?:funeral|company|vans|coolers|crematory)\b/i,
  /\b(?:operational (?:proof|evidence|company)|production[- ]ready|legally authori[sz]ed (?:release|signature)|measured (?:agent )?advantage)\b/i,
  /\b(?:live (?:national twin|operations|deployment)|(?:native|real) deployment (?:is )?(?:available|verified|enabled)|independent os isolation (?:is )?(?:available|verified))\b/i,
  /\b(?:full block.group network|Canadian (?:coverage|simulation)) (?:runs|available|in this tab)\b/i,
];

function checkCopy(text: string) {
  // HTMLRewriter returns source spelling for character references. Decode
  // once, including numeric references with an omitted final semicolon.
  const visible = text.replace(/&(?:#(x[\da-f]+|\d+);?|(?:nbsp|NonBreakingSpace|ensp|emsp|ThinSpace|Tab|NewLine|shy|ZeroWidthSpace);)/gi,
    (entity: string, code?: string) => {
      if (!code) return /^&(?:shy|ZeroWidthSpace);$/i.test(entity) ? "" : " ";
      const point = Number(/^x/i.test(code) ? "0" + code : code);
      return point <= 0x10ffff ? String.fromCodePoint(point) : "\ufffd";
    }).normalize("NFKC").replace(/[\u00ad\u200b\ufeff]/g, "").replace(/\s+/g, " ");
  for (const pattern of demoOnly) {
    const claim = visible.match(pattern);
    if (claim) throw Error("Unsupported operating claim in local demo — " + claim[0]);
  }
}

const copyAttributes = new Set([
  "content", "aria-label", "aria-description", "aria-valuetext", "aria-roledescription", "alt", "title", "placeholder",
]);
const copySelector = [...copyAttributes].map((name) => "[" + name + "]").join(",");
const cardFields = [
  "description", "og:description", "og:image", "og:image:alt",
  "twitter:description", "twitter:image", "twitter:image:alt",
];

function checkMarkup(markup: string) {
  const text: string[] = [];
  const labels: string[] = [];
  const fields: string[] = [];
  const card = new Map<string, string>();
  const hidden: string[] = [];
  const badges: string[] = [];
  const figures: string[] = [];
  new HTMLRewriter()
    .on(copySelector, { element(el) {
      for (const [name, value] of el.attributes) if (copyAttributes.has(name.toLowerCase())) labels.push(value);
    } })
    // Count conflicting declarations anywhere, but read only the active
    // head fields. A template or unrelated attribute cannot supply a card.
    .on("meta", { element(el) {
      for (const [attr, value] of el.attributes) {
        const key = value.trim().toLowerCase();
        if (/^(name|property)$/i.test(attr) && cardFields.includes(key)) fields.push(key);
      }
    } })
    .on("head > meta", { element(el) {
      const content = el.getAttribute("content");
      if (!content?.trim()) return;
      for (const attr of ["name", "property"]) {
        const key = el.getAttribute(attr);
        if (key && cardFields.includes(key) && key.startsWith("og:") === (attr === "property")) card.set(key, content);
      }
    } })
    .on("[data-scope]", { element(el) { badges.push(el.getAttribute("data-scope")!); } })
    .on("[data-fig]", { element(el) { figures.push(el.getAttribute("data-fig")!); } })
    .on('[hidden] [data-scope], [aria-hidden="true"] [data-scope], template [data-scope]', {
      element(el) { hidden.push(el.getAttribute("data-scope")!); },
    })
    .onDocument({ text(chunk) { text.push(chunk.text); } })
    .transform(markup);
  for (const value of labels) checkCopy(value);
  // Markup can separate words or style just part of one word.
  checkCopy(markup.replace(/<[^>]*>/g, " "));
  checkCopy(text.join(""));
  assert.equal(hidden.length, 0, "Hidden scope for " + hidden.join(", "));
  assert.deepEqual(figures.sort(), expectedFigures, "Missing or unreviewed demo");
  assert.deepEqual(fields.sort(), cardFields, "Missing or ambiguous card metadata");
  assert.deepEqual([...card.keys()].sort(), cardFields, "Missing active card metadata in head");
  return { badges, card };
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
  const markup = html.replace(/<script\b[^>]*>[\s\S]*?<\/script>/gi, "").replace(/<!--[\s\S]*?-->/g, "");
  const { badges, card } = checkMarkup(markup);
  // Keep the generated markup canonical as well as checking parsed elements.
  const figures = [...markup.matchAll(/\sdata-fig="([^"]+)"/g)].map((m) => m[1]!);
  assert.deepEqual(figures.sort(), expectedFigures, "Missing or unreviewed demo");
  for (const key of expectedScopes) {
    const badge = `<span data-scope="${key}">${escape(scopeAt(key))}</span>`;
    if (markup.split(badge).length !== 2) throw Error(`Missing, hidden or ambiguous scope for ${key}`);
  }
  assert.deepEqual(badges.sort(), expectedScopes, "Extra or ambiguous scope label");
  const start = markup.match(/<body [^>]*data-start="([^"]+)"/)?.[1];
  assert.equal(start, id === "home" ? undefined : id, "Wrong entry chapter");
  const prefix = id === "home" ? escape(overview) : scopeAt(id) + ". ";
  for (const name of ["description", "og:description", "twitter:description"]) {
    assert(card.get(name)?.startsWith(prefix), `Missing scope in card metadata for ${name}`);
    assert(markup.includes(`"${name}" content="${prefix}`), `Missing scope for ${name}`);
  }
  for (const key of ["og:image:alt", "twitter:image:alt"]) {
    const alt = id === "home" ? "A funeral home at night. Scripted Sim practice" : prefix;
    assert(card.get(key)?.startsWith(alt), `Missing scope in card metadata for ${key}`);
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
  return card;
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
  function parse<T>(asset: ReturnType<typeof data>): T {
    try {
      return JSON.parse(asset.bytes.toString("utf8"));
    } catch (cause) {
      throw new Error("Invalid demo data in " + asset.path, { cause });
    }
  }
  // An incomplete package cannot run the demos. Refuse it before solving
  // the winter network or traversing the chapter copies.
  const modules = [...home.matchAll(/<meta name="wasm-([\w-]+)" content="\/(assets\/[\w-]+\.\w+)">/g)];
  assert.deepEqual(modules.map(([, key]) => key!).sort(), [...moduleLabels].sort(), "Missing worker or WebAssembly capability");
  for (const [, key, path] of modules) {
    assert(key && path, "Missing module name or path");
    const bytes = read(path);
    if (path.endsWith(".wasm")) assert.equal(moduleName(path, bytes), key);
    else assert(workers.includes(key) && path.startsWith("assets/" + key + "-") && bytes.length > 0);
  }
  const finder = data("find.json");
  const entries = parse<Entry[]>(finder);
  checkFinder(entries, home);
  const index = data("twin.json");
  const network = parse<TwinFile>(index);
  const packed = data("twin.bin");
  assert.equal(network.data, packed.path);
  const comparison = compareNetworks(packed.bytes, network.meta);
  for (const id of ["home", ...chapters]) {
    const html = id === "home" ? home : doc(id + "/index.html");
    const card = checkPage(id, html);
    for (const [tag] of modules) assert(html.includes(tag), `${id} does not use the packaged worker or module`);
    assert(html.includes(`data-index="${finder.path}"`) && html.includes(`data-twin="${index.path}"`), "Stale map or finder");
    for (const [key, suffix] of [["og", ""], ["twitter", "-wide"]] as const) {
      const path = `media/share/${id}${suffix}.jpg`;
      const version = assetHash(read(path));
      assert.equal(card.get(key + ":image"), `${origin}/${path}?v=${version}`, "Stale card metadata for " + id);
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
