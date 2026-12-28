import { beforeAll, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { gunzipSync } from "node:zlib";
import { checkCountyRows, checkFinder, checkPage, checkRoutes, checkSiteScope } from "./check-scope";
import { webRoot } from "./distribution";
import { verifiedSite } from "./site-package";
import { compareNetworks } from "./proximity";
import { scopeAt, searchEntry } from "./scope";
import { privateBuild, verifyExamples } from "./verify-scope";
import { finding } from "./figures/audit";
import { examples, request as words, view as wording, type Answer as Words } from "./figures/phrases";
import { bind } from "./client/engine";
import { Practice } from "./client/practice";
import { company, moduleBytes } from "./kernel";
import { Twin } from "./model/twin";
import reference from "../data/twin-check.json";

let out: string;
let paths: string[];
let built: ReturnType<typeof checkSiteScope>;
let winterMap: Twin;
beforeAll(() => {
  out = privateBuild();
  paths = Object.keys(verifiedSite(webRoot, out).files);
  built = checkSiteScope(out, paths);
  // Construct the national distance index with the rest of the package.
  // The calendar test runs both days on this independent copy of the served map.
  winterMap = new Twin(gunzipSync(built.packed), built.network.meta);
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

test("company and custody controls are read-only until the figure binds them", () => {
  const page = (name: string) => readFileSync(join(out, name, "index.html"), "utf8");
  const companyPage = page("company");
  const custodyPage = page("custody");
  for (const [name, chapter, count] of [
    ["day", companyPage, 3], ["trade", companyPage, 10], ["desk", companyPage, 3],
    ["schedules", custodyPage, 2], ["cooler", custodyPage, 7],
  ] as const) {
    for (const html of [built.home, chapter]) {
      const figure = html.match(new RegExp(`<figure [^>]*data-fig="${name}"[^>]*>[\\s\\S]*?</figure>`))?.[0];
      const controls = figure?.match(/<(?:button|input) [^>]*>/g) ?? [];
      expect(controls).toHaveLength(count);
      for (const control of controls) expect(control).toContain(" disabled");
    }
  }
  expect(companyPage).toContain("Each case uses one slot");
  expect(companyPage).toContain("Erlang A");
  expect(companyPage).toContain("Average caller patience");
  expect(custodyPage).toContain("Totals by 24-hour day");
  expect(custodyPage).not.toContain("The daily report never changes");
});

test("a local wording receipt cannot clear a message or a release", () => {
  const { home } = built;
  const site = verifiedSite(webRoot, out);
  const ask = bind(new WebAssembly.Module(readFileSync(join(out, site.modules.engine))));
  const check = (text: string) => ask<Words>(words(text));
  type Row = { id: string; phrase: string; milestone: string; status: string };
  const registry = Bun.TOML.parse(readFileSync(join(webRoot, "../registries/no_claim_words.toml"), "utf8")) as { word: Row[] };
  const rows = registry.word
    .filter((row) => row.status === "active" && row.milestone === "M0");
  expect(rows.length).toBeGreaterThan(0);
  expect(home).toContain(`data-phrases="${rows.length}"`);
  expect(home).toContain("It cannot verify the facts, approve a message or send it.");
  expect(home).toContain('autocomplete="off" disabled>');
  expect(home.match(/data-try="\d+" disabled/g)?.length).toBe(examples.length);
  for (const { id, phrase } of rows) {
    const text = `📝 <sample> ${phrase}`;
    const result = check(text);
    expect(result.receipt).toBeNull();
    expect(result.hits.map((hit) => hit.rule)).toEqual([id]);
    expect(wording(text, result, rows.length)).toContain(`📝 &lt;sample&gt; <mark>${phrase}</mark>`);
  }
  for (const text of ["Release the remains.", examples[3]!]) {
    const result = check(text);
    expect(result.hits).toEqual([]);
    expect(result.receipt).toMatch(/^[a-f0-9]{64}$/);
    const html = wording(text, result, rows.length);
    expect(html).toContain(`No matches among the ${rows.length} listed phrases.`);
    expect(html).toContain("This check cannot approve a message or authorize an action.");
    expect(html).not.toMatch(/clear to send|call ok/i);
    for (const receipt of [null, "", "missing"]) {
      expect(wording(text, { ...result, receipt }, rows.length)).toContain("No result");
    }
    for (const count of [0, NaN]) expect(wording(text, result, count)).toContain("No result");
  }
  expect(wording("  ", check("  "), rows.length)).toContain("Type a sample sentence");
});

test("money previews name the synthetic edition and keep the cancellation choices read-only until bound", () => {
  const money = readFileSync(join(out, "money/index.html"), "utf8");
  const preview = money.match(/<figure [^>]*data-fig="preneed"[^>]*>[\s\S]*?<\/figure>/)?.[0];
  expect(preview).toContain("Synthetic edition US-TX-PRENEED-2026-SYNTH");
  expect(preview?.match(/<button [^>]*data-v="[^"]+"[^>]* disabled>/g)).toHaveLength(5);
  expect(money).toContain("Florida example");
  expect(money).toContain("shortfall using the shortcut");
  expect(money).not.toContain("comes up short on every contract");
  expect(money).not.toContain("end after 47");
  expect(money).toContain("waits for the later one");
});

test("the shift and auditor render a read-only preview until the tab opens a real ledger", () => {
  const html = built.home;
  const disabled = (attribute: string, count: number) => {
    const buttons = html.match(new RegExp(`<button [^>]* ${attribute}="[^"]+"[^>]*>`, "g")) ?? [];
    expect(buttons.length).toBe(count);
    for (const button of buttons) expect(button).toContain(" disabled");
  };
  disabled("data-move", 11);
  disabled("data-at", 128);
  disabled("data-check", 3);
  expect(html).toContain('data-deadlines aria-expanded="false" aria-controls="shift-times" disabled');
  expect(html).toContain('id="shift-times" aria-live="polite"></div>');
  expect(html).toContain("Scripted preview");
  expect(html).toContain("data-restart disabled");
  expect(html).not.toContain("Your shift starts now.");
  expect(html).not.toContain("These are the real bytes");
});

test("equal record counts cannot substitute another shift's custody or journal heads", () => {
  const writer = new WebAssembly.Module(moduleBytes("company"));
  const reader = new WebAssembly.Module(moduleBytes("fdcare"));
  const shift = (ids: readonly string[]) => {
    const p = new Practice(writer);
    const moves = ids.map((id) => p.move(id));
    expect(moves.every((move) => move.ok && move.commit)).toBe(true);
    expect(() => p.fdcare(["ledger", "verify"])).toThrow("isn’t loaded yet");
    p.install(reader);
    const reply = p.fdcare(["ledger", "verify", "--json"]);
    expect(reply.code).toBe(0);
    const show = (out: string, history = moves) => finding("verify", { ...reply, out }, 0, p.night, history);
    expect(show(reply.out)).toContain("finding yes");
    return { night: p.night, moves, out: reply.out, show };
  };
  const release = "release-1001";
  const sign = "countersign-1005";
  const cool = "cool-1004";
  type Cell = { cell: string; record_count: string; head_digest: string };
  type Head = { cell: string; digest: string };
  const read = (out: string) => {
    try {
      return JSON.parse(out) as { data: { cells: Cell[] }; anchor: { heads: Head[] } };
    } catch (cause) {
      throw new Error("Expected a JSON ledger verification", { cause });
    }
  };
  const counts = (out: string) => read(out).data.cells.map(({ cell, record_count }) => [cell, record_count]);
  for (const [left, right] of [
    [[release], [sign]],
    [[release, sign], [sign, release]],
    [[release, cool, sign], [sign, release, cool]],
  ] as const) {
    const a = shift(left);
    const b = shift(right);
    expect(a.night.cert).toBe(b.night.cert);
    expect(counts(a.out)).toEqual(counts(b.out));
    expect(a.show(b.out)).toContain("finding no");
    expect(b.show(a.out)).toContain("finding no");
    for (const cell of ["CELL-CUST", "CELL-OPJ"]) {
      const mixed = read(a.out);
      const row = mixed.data.cells.find((r) => r.cell === cell);
      const other = read(b.out).data.cells.find((r) => r.cell === cell);
      const head = mixed.anchor.heads.find((h) => h.cell === cell);
      if (!row || !other || !head) throw new Error(`Missing ${cell} in a verified shift`);
      expect(row.head_digest).not.toBe(other.head_digest);
      row.head_digest = other.head_digest;
      head.digest = other.head_digest;
      expect(a.show(JSON.stringify(mixed))).toContain("finding no");
    }
    if (a.moves.length > 1) {
      const history = [b.moves[0]!, ...a.moves.slice(1)];
      expect(a.show(a.out, history)).toContain("finding no");
    }
  }
}, 60_000);

test("a clean audit must cover this company and every accepted move exactly once", () => {
  const p = company();
  const verify = () => p.fdcare(["ledger", "verify", "--json"]);
  const before = verify();
  const verified = (raw: string) => finding("verify", { ...before, out: raw }, 0, p.night);
  expect(verified(before.out)).toContain("finding yes");
  expect(verified("")).toContain("finding no");
  // A self-consistent answer must still agree with each original writer head.
  for (const [cell, head] of Object.entries(p.night.heads)) {
    const other = Object.values(p.night.heads).find((h) => h.digest !== head.digest)!;
    const changed = before.out.replaceAll(head.digest, other.digest);
    expect(changed, cell).not.toBe(before.out);
    expect(verified(changed), cell).toContain("finding no");
  }
  const changed = (edit: (result: {
    world: { tenant: string };
    refusal: unknown;
    data: { verified: boolean; cells: { uncommitted_tail_bytes: string }[] };
    anchor: { heads: { digest: string }[] };
  }) => void) => {
    const result = JSON.parse(before.out);
    edit(result);
    expect(verified(JSON.stringify(result))).toContain("finding no");
  };
  changed((r) => { r.world.tenant = "other"; });
  changed((r) => { r.refusal = { code: "FDCARE-REF-235" }; });
  changed((r) => { r.data.verified = false; });
  changed((r) => { r.data.cells.pop(); });
  changed((r) => { r.data.cells[0] = r.data.cells[1]!; });
  changed((r) => { r.anchor.heads[0]!.digest = r.anchor.heads[1]!.digest; });
  changed((r) => { r.data.cells[0]!.uncommitted_tail_bytes = "1"; });
  const refused = p.move("cool-1004");
  expect(refused.code).toBe(123);
  expect(refused.commit).toBeUndefined();
  expect(finding("verify", verify(), 0, p.night, [refused])).toContain("finding yes");
  const release = p.move("release-1001");
  expect(release.ok).toBe(true);
  const moves = [refused, release];
  const after = verify();
  expect(finding("verify", after, 0, p.night, [{ ...release, commit: undefined }])).toContain("finding no");
  expect(finding("verify", before, 0, p.night, moves)).toContain("finding no");
  expect(verified(after.out)).toContain("finding no");
  expect(finding("verify", after, 0, p.night, moves)).toContain("finding yes");
  expect(finding("verify", after, 1, p.night, moves)).toContain("finding no");
  const replay = () => p.fdcare(["replay", p.night.cert]);
  const matched = replay();
  expect(finding("replay", matched, 0, p.night)).toContain("finding yes");
  p.flip(p.peek().from);
  expect(finding("replay", matched, 1, p.night)).toContain("finding no");
  expect(finding("replay", replay(), 1, p.night)).toContain("Caught.");
  const damaged = verify();
  expect(finding("verify", damaged, 1, p.night, moves)).toContain("Caught.");
  expect(finding("verify", damaged, 0, p.night, moves)).toContain("The check failed.");
  expect(finding("verify", { ...damaged, code: 3 }, 1, p.night, moves)).toContain("The check failed.");
  expect(finding("verify", { ...damaged, err: "Other error: " + damaged.err }, 1, p.night, moves)).toContain("The check failed.");
  p.mend();
  expect(finding("verify", verify(), 0, p.night, moves)).toContain("finding yes");
  p.restart();
  expect(verified(before.out)).toContain("finding yes");
  expect(verified(after.out)).toContain("finding no");
}, 120_000);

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

test("the county inventory binds each closure and cooler to the same retained row", () => {
  const { counties, network: { centers } } = built;
  checkCountyRows(counties, centers);
  expect(() => checkSiteScope(out, paths.filter((p) => !p.startsWith("data/counties.")))).toThrow("Missing counties.json");
  const co = counties.names.findIndex((name, i) => name === "Washington County" && counties.states[i] === "CO");
  const or = counties.names.findIndex((name, i) => name === "Washington County" && counties.states[i] === "OR");
  expect(co).toBeGreaterThanOrEqual(0);
  expect(or).toBeGreaterThanOrEqual(0);
  const swap = <T>(values: T[], a = co, b = or) => values.with(a, values[b]!).with(b, values[a]!);
  const mismatch = "County data mismatch at FIPS 08121";
  expect(() => checkCountyRows({ ...counties, states: swap(counties.states) }, centers)).toThrow(mismatch);
  for (const key of ["pop", "x", "y"] as const) {
    expect(() => checkCountyRows({ ...counties, [key]: swap(counties[key]) }, centers)).toThrow(mismatch);
  }
  expect(() => checkCountyRows({ ...counties, names: swap(counties.names, co, co + 1) }, centers)).toThrow(mismatch);
  const deaths = swap(counties.deaths, co * 5 + 4, or * 5 + 4);
  expect(() => checkCountyRows({ ...counties, deaths }, centers)).toThrow(mismatch);
  expect(() => checkCountyRows({ ...counties, deaths: deaths.slice(1) }, centers)).toThrow("five years");
  expect(() => checkCountyRows({ ...counties, seasons: {} }, centers)).toThrow("seasonal inputs");
  expect(() => checkCountyRows({ ...counties, height: counties.height + 0.01 }, centers)).toThrow("map height");
  expect(() => checkCountyRows(counties, [swap(centers[0]), centers[1]])).toThrow(mismatch);
  expect(() => checkCountyRows(counties, [centers[0], swap(centers[1])])).toThrow(mismatch);
  expect(() => checkCountyRows(counties, [centers[0].slice(1), centers[1]])).toThrow("Incomplete county column");
});

test("the initial winter preview names its date and never takes input before handlers bind", () => {
  for (const page of [built.home, readFileSync(join(out, "twin/index.html"), "utf8")]) {
    const lab = page.match(/<figure [^>]*data-fig="lab"[\s\S]*?<\/figure>/)?.[0] ?? "";
    const controls = lab.match(/<(?:button|input) [^>]*>/g) ?? [];
    expect(controls).toHaveLength(16);
    for (const tag of controls) expect(tag).toContain(" disabled");
    const picker = controls.filter((tag) => tag.includes('role="combobox"'));
    expect(picker).toHaveLength(1);
    expect(picker[0]).toContain('id="closure-q"');
    expect(picker[0]).toContain('aria-controls="closure-list"');
    expect(lab).toContain('<ul id="closure-list" role="listbox"');
    const day = controls.find((tag) => tag.includes("data-scrub"));
    expect(day).toContain('value="22"');
    expect(day).toContain('aria-valuetext="Thursday, January 23"');
    expect(lab).toContain('data-compare="21"');
    expect(lab).toContain('aria-label="103,763,372"');
    expect(lab).toContain("3,693,314 residents");
  }
});

test("the winter control is bound to the exact packaged network, observation and study", () => {
  const { packed, network, home } = built;
  const stale = Buffer.from(packed);
  stale[stale.length - 1] = stale[stale.length - 1]! ^ 1;
  expect(() => compareNetworks(stale, network.meta)).toThrow("Network edition changed");
  expect(() => compareNetworks(packed, { ...network.meta, start: "2025-01-02" })).toThrow("observation date");
  expect(() => checkPage("home", home.replace('data-study="2025-01-22"', 'data-study="2025-01-23"'))).toThrow("study date");
  expect(() => checkPage("home", home.replace('data-compare="21"', 'data-compare="22"'))).toThrow("selector");
});

test("the winter calendar counts every listing inside each closed cell", () => {
  const map = winterMap;
  expect(map.people.reduce((a, b) => a + b, 0)).toBe(map.meta.residents);
  expect(map.listings.reduce((a, b) => a + b, 0)).toBe(map.meta.listings);
  const controls = reference.days.filter(({ day }) => day === 45 || day === 54);
  expect(controls.map(({ day }) => day)).toEqual([45, 54]);
  for (const { day, sites, outside } of controls) {
    const answer = map.apply({ kind: "cold", threshold: 3, day });
    const cells = map.closed.reduce((a, b) => a + b, 0);
    const listings = map.listings.reduce((total, n, i) => total + (map.closed[i] ? n : 0), 0);
    expect([cells, answer.out]).toEqual([sites, outside]);
    expect(listings).toBeGreaterThan(cells);
    expect(answer.closed).toBe(listings);
    expect(answer.far + answer.same + answer.moved + answer.out).toBe(map.meta.residents);
    const plan = map.recover(25);
    expect(plan.reachable).toBe(answer.moved);
    expect(plan.cut).toBe(plan.best);
    expect([listings, plan.best]).toEqual(day === 45 ? [2408, 2166910] : [96, 188295]);
  }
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
    "<p>Clear to send.</p>",
    "<p aria-label='Approved&nbsp;to send'></p>",
    "<p>Safe to <em>send</em>.</p>",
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
