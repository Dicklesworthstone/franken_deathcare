import { beforeAll, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { checkFinder, checkPage, checkRoutes, checkSiteScope } from "./check-scope";
import { webRoot } from "./distribution";
import { verifiedSite } from "./site-package";
import { compareNetworks } from "./proximity";
import { scopeAt, searchEntry } from "./scope";
import { privateBuild, verifyExamples } from "./verify-scope";

let out: string;
let paths: string[];
let built: ReturnType<typeof checkSiteScope>;
beforeAll(() => {
  out = privateBuild();
  paths = Object.keys(verifiedSite(webRoot, out).files);
  built = checkSiteScope(out, paths);
}, 300_000);

test("each private slider starts with a readable value and waits for its input handler", () => {
  const ranges = [...built.home.matchAll(/<label class="range" data-range="([^"]+)">.*?<output>([^<]*)<\/output><\/span>(<input [^>]+>)<\/label>/g)];
  expect(ranges.map(([, name]) => name)).toEqual(expect.arrayContaining(["now", "cases", "share", "days", "sites"]));
  expect(ranges.length).toBe((built.home.match(/data-range="/g) ?? []).length);
  for (const [, , shown, tag] of ranges) {
    expect(tag).toContain('type="range" disabled');
    expect(tag).toContain(`aria-valuetext="${shown}"`);
  }
});

test("the packaged shift changes capacity, observes refusal 120 and returns to its own 72 records", () => {
  const r = verifyExamples(out);
  expect(r).toMatchObject({
    records: 72, occupied: [3, 2, 3], full_refusal: 123, repeat_release_refusal: 120,
    county_count: 3144, kalawao_bays: 0, mcpherson_bays: 1, bristol_bays: 4, rankin_pooled: 16,
    wall_minutes: [2820, 2880, 2940, 2850], refused_starts: ["NonexistentGap", "AmbiguousFoldWithoutOffset"],
    independent_views: true, reset_verified: true, role: "owner-local-sim",
    study_date: "2025-01-22", freezing_days: 3, extra: 25,
    tract_outside: 73_364_433, flow: 8_134_704, cut: 8_134_704,
    study_outside: 73_381_892, study_flow: 8_358_588,
  });
  expect(r.alternate_outside).not.toBe(r.tract_outside);
}, 300_000);

test("the winter control is bound to the exact packaged network, observation and study", () => {
  const { packed, network, home } = built;
  const stale = Buffer.from(packed);
  stale[stale.length - 1] = stale[stale.length - 1]! ^ 1;
  expect(() => compareNetworks(stale, network.meta)).toThrow("Network edition changed");
  expect(() => compareNetworks(packed, { ...network.meta, start: "2025-01-02" })).toThrow("observation date");
  expect(() => checkPage("home", home.replace('data-study="2025-01-22"', 'data-study="2025-01-23"'))).toThrow("study date");
  expect(() => checkPage("home", home.replace('data-compare="21"', 'data-compare="22"'))).toThrow("selector");
});

test("no hidden entry, missing demo or unscoped finder item can ride on working examples", () => {
  const { home, entries } = built;
  const pages = paths.filter((p) => p.endsWith(".html"));
  const map = readFileSync(join(out, "sitemap.xml"), "utf8");
  expect(() => checkRoutes([...pages, "live/index.html"], map)).toThrow("hidden page");
  expect(() => checkRoutes(pages, map.replace("/company/", "/live/"))).toThrow("sitemap");
  expect(() => checkPage("company", home)).toThrow("entry chapter");
  expect(() => checkSiteScope(out, paths.filter((p) => !p.endsWith(".wasm")))).toThrow("Unknown asset");
  expect(() => checkSiteScope(out, paths.filter((p) => !p.startsWith("assets/clock-")))).toThrow("Unknown asset");
  expect(() => checkPage("home", home.replace('data-fig="audit"', 'data-fig="trader"'))).toThrow("unreviewed demo");
  expect(() => checkPage("home", home.replace('data-move="release-1001"', ""))).toThrow("practice move");
  expect(() => checkFinder([...entries, ["Command", "Dispatch", "Real", "agents", "#real"]], home)).toThrow("Hidden");
  expect(() => checkFinder(entries.map((r) => r[4] === "#journey" ? [r[0], r[1], "Live routing", r[3], r[4]] : r), home)).toThrow("Missing scope");
  expect(() => scopeAt("deploy")).toThrow("No scope");
  expect(searchEntry(["Section", "Map", "Closure", "twin", "#lab"])[2]).toBe("US tract model · Closure");
});

test("local Sim, static road and historical replay qualifications survive direct routes and accessibility metadata", () => {
  const { home } = built;
  for (const target of ["company", "twin", "agents", "evidence"]) {
    const page = readFileSync(join(out, target, "index.html"), "utf8");
    expect(() => checkPage(target, page)).not.toThrow();
    for (const slot of ["<h2>", '<p aria-label="', '<img alt="', '<meta property="og:description" content="']) {
      const claims = slot + 'AI agents can run a funeral company"></p>';
      expect(() => checkPage(target, page.replace("</body>", claims + "</body>"))).toThrow("Unsupported operating claim");
    }
  }
  expect(() => checkPage("home", home.replace("US tract model", "Full block-group network in this tab"))).toThrow();
  expect(home).toContain("Historical replay");
  expect(home).toContain("Precomputed study");
  expect(home).toContain("Shared Sim company");
});

test("the same operating claim is refused in rendered copy, accessible names and card metadata", () => {
  const { home } = built;
  const append = (fragment: string) => checkPage("home", home.replace("</body>", fragment + "</body>"));
  for (const fragment of [
    "<p aria-label='AI agents can run a funeral company'></p>",
    '<img ALT = "AI agents can run a funeral company">',
    "<meta name='description' content='AI agents can r&#117;n a funeral company'>",
    "<input title=production&#45;ready>",
    "<span aria-description='Live&#x20;operations'></span>",
    "<p>AI agents can r&#117;n a funeral company</p>",
    "<p>AI agents can ru<em>n</em> a funeral company</p>",
    "<p>AI agents&Tab;can&#8239;run a fun&shy;eral company</p>",
  ]) expect(() => append(fragment)).toThrow("Unsupported operating claim");
  expect(() => append("<p title='Local simulation'>Scripted <em>Sim</em> practice</p>")).not.toThrow();
  expect(() => append('<script type="application/json">"Live operations"</script>')).not.toThrow();
});

test("a commented or hidden qualification cannot stand in for a visible scope", () => {
  const { home } = built;
  const badge = '<span data-scope="home">Local simulation</span>';
  expect(home).toContain(badge);
  for (const replacement of [
    "<!--" + badge + "-->",
    "<span hidden>" + badge + "</span>",
    '<span aria-hidden="true">' + badge + "</span>",
    "<template>" + badge + "</template>",
  ]) expect(() => checkPage("home", home.replace(badge, replacement))).toThrow(/scope for home/i);
});

test("unreviewed demos and conflicting labels cannot hide behind alternate attribute syntax", () => {
  const { home } = built;
  const append = (fragment: string) => checkPage("home", home.replace("</body>", fragment + "</body>"));
  expect(() => append("<div data-fig='trader'></div>")).toThrow("unreviewed demo");
  expect(() => append("<div DATA-FIG = lab></div>")).toThrow("unreviewed demo");
  expect(() => append('<span data-scope="home">Other</span>')).toThrow("ambiguous scope");
  expect(() => append("<span data-scope='trader'>Other</span>")).toThrow("ambiguous scope");
});

test("each preview reads one qualified description, image and alternative from the document head", () => {
  const page = readFileSync(join(out, "company/index.html"), "utf8");
  const tag = page.match(/<meta property="og:description" [^>]*>/)![0];
  expect(tag).toContain('content="Sim practice. ');
  expect(() => checkPage("company", page)).not.toThrow();
  for (const replacement of [
    '<meta property="og:description" content="Operating results">' + tag,
    tag.replace("property=", "id="),
    tag.replace("property=", "name="),
    "<template>" + tag + "</template>",
    tag + "<meta NAME='TWITTER:IMAGE' content='missing.jpg'>",
    tag + '<meta name="twitter:image:alt" content="Practice">',
  ]) expect(() => checkPage("company", page.replace(tag, replacement))).toThrow(/card metadata/i);
  const outside = page.replace(tag, "").replace("</body>", tag + "</body>");
  expect(() => checkPage("company", outside)).toThrow(/card metadata/i);
});
