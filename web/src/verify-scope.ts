/** Execute a fresh private build without a network or publisher. Each
 * assertion below uses the packaged bytes, including the CLI reading the
 * same in-memory custody register as the shift. */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { gunzipSync } from "node:zlib";
import { checkSiteScope } from "./check-scope";
import { bind } from "./client/engine";
import { Practice, type Entry } from "./client/practice";
import { checkLocalPolicy, digest, freshOutput, webRoot } from "./distribution";
import { verifiedSite } from "./site-package";
import { finding } from "./figures/audit";
import { countySearch, latest, type Counties } from "./figures/_counties";
import { lever, request as sizing, view as cooler, type Plan } from "./figures/county";
import { countiesUrl } from "./site-data";
import { initial, request, type Answer } from "./figures/day";
import { refusal, request as clock, starts, view as wait, type Answer as Wait } from "./figures/wait";
import { people } from "./model/shift";
import { Twin } from "./model/twin";
import { studyDate } from "./proximity";
import { siteHandler } from "./serve";

export function privateBuild() {
  const box = freshOutput(webRoot, ".preview/demo-scope-" + crypto.randomUUID());
  const out = join(box, "site");
  const built = Bun.spawnSync({
    cmd: [process.execPath, "--no-install", "--no-env-file", "src/build.ts"],
    env: { PATH: dirname(process.execPath), HOME: box, BUN_CONFIG_NO_INSTALL: "1", OUT_DIR: out, CI: "1" },
    cwd: webRoot,
    stdin: "ignore", stdout: "pipe", stderr: "pipe",
  });
  if (built.exitCode !== 0) throw Error("Local build failed. Inspect bun run build before crediting a browser example.");
  return out;
}

export function verifyExamples(out: string) {
  const site = verifiedSite(webRoot, out);
  const files = Object.keys(site.files);
  const { home, network, packed, comparison } = checkSiteScope(out, files);
  const serve = siteHandler(out);
  const get = (path: string) => serve(new Request("http://127.0.0.1:8788/" + path));
  assert.equal(get("operations/").status, 404);
  for (const path of files.filter((p) => p.endsWith("/index.html"))) {
    assert.equal(get(path.replace(/index\.html$/, "")).status, 200);
  }
  const load = (name: keyof typeof site.modules) => {
    const path = site.modules[name];
    assert.equal(get(path).status, 200);
    const bytes = readFileSync(join(out, path));
    assert.equal(digest(bytes), site.files[path]);
    return new WebAssembly.Module(bytes);
  };
  const p = new Practice(load("company"), load("fdcare"));
  const engine = bind(load("engine"));
  const wallMinutes = [starts.spring!, starts.plain!, starts.autumn!, "2027-03-12T02:30"].map((local, i) => {
    const result = engine<Wait>(clock(local)!);
    assert.equal(result.elapsedMinutes, 2880);
    assert.equal(result.bindingMinutes, Math.max(result.elapsedMinutes, result.clockMinutes));
    assert.equal(result.binding, result.byClock ? result.onTheClock : result.elapsed);
    const html = wait(result);
    if (i === 0) assert(home.includes(html), "Stale first wait in the built page");
    if (i === 3) assert(html.includes("47 h 30 min") && html.includes("first valid minute"));
    return result.clockMinutes;
  });
  const refusedStarts = ["2027-03-14T02:30", "2027-11-07T01:30"].map((local) => {
    try {
      engine<Wait>(clock(local)!);
    } catch (error) {
      assert(error instanceof Error && refusal(error.message)?.includes("FDCARE-REF-109"));
      return error.message.match(/NonexistentGap|AmbiguousFoldWithoutOffset/)?.[0];
    }
    assert.fail("The clock accepted a skipped or repeated start");
  });
  assert.deepEqual(wallMinutes, [2820, 2880, 2940, 2850]);
  assert.deepEqual(refusedStarts, ["NonexistentGap", "AmbiguousFoldWithoutOffset"]);
  const countyFile = countiesUrl.slice(1);
  assert.equal(get(countyFile).status, 200);
  const bytes = readFileSync(join(out, countyFile));
  assert.equal(digest(bytes), site.files[countyFile]);
  const counties: Counties = JSON.parse(bytes.toString("utf8"));
  assert.equal(counties.names.length, 3144);
  const order = counties.names.map((_, i) => i).sort((a, b) => latest(counties, b) - latest(counties, a));
  const find = countySearch(counties, order);
  for (const [i, name] of counties.names.entries()) {
    const place = `${name}, ${counties.states[i]}`;
    assert.equal(find(place)[0], i, `The county picker selects another row for ${place}`);
  }
  function estimate(place: string, calls: number) {
    const i = counties.names.findIndex((name, i) => `${name}, ${counties.states[i]}` === place);
    assert(i >= 0, place);
    const count = latest(counties, i);
    const season = counties.seasons[counties.states[i]!]!;
    const query = sizing(lever, count, season);
    assert.equal(query.cases, calls);
    const plan = engine<Plan>(query);
    const html = cooler(lever, place, count, season, plan);
    assert(!/NaN|Infinity|undefined/.test(html), place);
    assert(html.includes(`Expected calls a year</dt><dd>${calls}</dd>`), place);
    assert(html.includes(`Modeled bays per home</dt><dd>${plan.bays}</dd>`), place);
    if (calls === 0) {
      assert.equal(plan.peakLagDays, null);
      assert.equal(plan.pooledBays, 0);
      assert(!html.includes('class="odds"'));
    } else {
      assert.equal(plan.peakLagDays, 3);
      assert(plan.peak > Math.max(...plan.curve));
      assert(plan.turnedAway[plan.bays - 1]! > lever.target && plan.turnedAway[plan.bays]! <= lever.target);
    }
    return plan;
  }
  const kalawao = estimate("Kalawao County, HI", 0);
  const mcpherson = estimate("McPherson County, NE", 0.16);
  const bristol = estimate("Bristol city, VA", 25.6);
  const rankin = estimate("Rankin County, MS", 116.24);
  assert.deepEqual([kalawao.bays, mcpherson.bays, bristol.bays, rankin.pooledBays], [0, 1, 4, 16]);
  const colorado = estimate("Washington County, CO", 4.48);
  assert.deepEqual([colorado.bays, colorado.pooledBays], [2, 3]);
  const planner = () => engine<Answer>(request(initial));
  const schedule = planner();
  assert.equal(schedule.cycles.length, initial.cases);
  assert(schedule.makespan <= schedule.inOrder.makespan && schedule.evaluated > 0);
  const run = (...args: string[]) => {
    const result = p.fdcare([...args, "--json"]);
    assert.equal(result.code, 0, args.join(" "));
    const json = JSON.parse(result.out);
    assert.equal(json.status, "ok");
    assert.equal(json.world.kind, "sim");
    assert.equal(json.world.instance, "W-night");
    return json.data;
  };
  const ledger = () => run("ledger", "verify").cells as { cell: string; head_digest: string; record_count: string }[];
  const original = ledger();
  const first = p.night;
  const initialBytes = p.peek();
  assert.equal(first.records, 72);
  assert.equal(original.reduce((total, cell) => total + Number(cell.record_count), 0), first.records);
  assert(home.includes(`data-proof="${first.output}"`), "Stale practice replay on the home page");
  const entries: Entry[] = [...first.entries];
  function move(id: string, code?: number) {
    const answer = p.move(id);
    assert.equal(answer.id, id);
    assert.equal(answer.ok, code === undefined, id);
    assert.equal(answer.code, code, id);
    if (answer.ok) {
      assert.match(answer.digest!, /^[0-9a-f]{64}$/);
      entries.push(answer);
    }
    return answer;
  }
  function occupied(want: number) {
    const [site] = run("ops", "capacity", "show", "--site", "S-10").capacity.sites;
    assert.equal(site.site, "S-10");
    assert.equal(site.rated_bays, "3");
    assert.equal(site.refrigerated_occupancy, String(want));
    assert.equal(site.free_bays, String(3 - want));
    assert.equal(people(entries).filter((person) => typeof person.spot === "number").length, want);
    return Number(site.refrigerated_occupancy);
  }
  const start = occupied(3);
  const full = move("cool-1004", 123);
  move("cool-1004", 123);
  assert.deepEqual(ledger(), original, "A refused retry wrote to the Sim ledger");
  const release = move("release-1001");
  const releasedBooks = p.fdcare(["ledger", "verify", "--json"]);
  assert(finding("verify", releasedBooks, 0, first, [full, release]).includes("finding yes"));
  const released = occupied(2);
  move("cool-1004");
  const cooled = occupied(3);
  move("countersign-1005");
  assert.equal(people(entries).find(({ id }) => id === "1005")?.spot, "receiving");
  const changed = ledger();
  assert.notDeepEqual(changed, original);
  const second = move("release-1001", 120);
  assert.deepEqual(ledger(), changed);

  const twin = new Twin(gunzipSync(packed), network.meta);
  // Exercise both namesakes before establishing the winter state that
  // must survive a company restart.
  for (const [place, outside] of [["Washington County, CO", 2_735], ["Washington County, OR", 78_658]] as const) {
    const county = find(place)[0];
    assert(county !== undefined, place);
    assert.equal(twin.loseCounty(county), outside, place);
    assert.equal(twin.apply({ kind: "county", county }).out, outside, place);
  }
  const { event, extra, tract, fine } = comparison;
  assert.equal(twin.apply(event).out, tract.outside);
  assert.equal(twin.recover(extra).cut, tract.best);
  const nextDay = { ...event, day: event.day + 1 };
  const other = twin.apply(nextDay);
  const alternative = twin.recover(extra);
  assert.notEqual(other.out, tract.outside);
  assert.equal(alternative.best, alternative.cut);
  assert.deepEqual(ledger(), changed, "A map change reached the company");
  assert.deepEqual(planner(), schedule, "The map or the shift changed an independent schedule");

  // Tampering with the practice disk must be visible from the CLI, unlike
  // changing a map slider. A restart must also discard this corruption.
  p.flip(p.peek().from);
  assert.notEqual(p.fdcare(["ledger", "verify"]).code, 0);
  p.restart();
  assert.deepEqual(p.night.entries, first.entries);
  assert.deepEqual(p.night.heads, first.heads);
  assert.equal(p.night.cert, first.cert);
  assert.equal(p.night.output, first.output);
  assert.equal(p.night.records, first.records);
  assert.deepEqual(p.peek(), initialBytes);
  assert.deepEqual(ledger(), original);
  const replay = p.fdcare(["replay", first.cert]);
  assert.equal(replay.code, 0);
  assert(replay.out.includes(first.output));
  assert(finding("replay", replay, 0, first).includes("finding yes"));
  assert(finding("replay", replay, 0, { ...first, records: first.records + 1 }).includes("finding no"));
  assert.deepEqual(twin.recover(extra), alternative, "A company restart reset the map");
  move("cool-1004", 123);
  assert.deepEqual(ledger(), original);

  // A countersignature and a release each add one custody record and one
  // journal record. Neither successful check can stand in for the other.
  const signature = p.move("countersign-1005");
  assert(signature.ok);
  const signedBooks = p.fdcare(["ledger", "verify", "--json"]);
  assert(finding("verify", signedBooks, 0, p.night, [signature]).includes("finding yes"));
  assert(finding("verify", signedBooks, 0, first, [release]).includes("finding no"));
  assert(finding("verify", releasedBooks, 0, p.night, [signature]).includes("finding no"));
  p.restart();
  assert.deepEqual(ledger(), original);
  assert.deepEqual(verifiedSite(webRoot, out), site);

  return {
    role: "owner-local-sim", records: p.night.records, replay_output: p.night.output,
    company_sha256: site.files[site.modules.company], cli_sha256: site.files[site.modules.fdcare],
    engine_sha256: site.files[site.modules.engine], network_sha256: digest(packed),
    census_sha256: digest(readFileSync(join(webRoot, "data/counties.json"))),
    deaths_sha256: digest(readFileSync(join(webRoot, "data/deaths.json"))),
    county_count: counties.names.length, kalawao_bays: kalawao.bays, mcpherson_bays: mcpherson.bays,
    wall_minutes: wallMinutes, refused_starts: refusedStarts,
    bristol_bays: bristol.bays, rankin_pooled: rankin.pooledBays,
    metadata_sha256: digest(readFileSync(join(webRoot, "data/twin.json"))),
    control_sha256: digest(readFileSync(join(webRoot, "data/twin-check.json"))),
    study_sha256: digest(readFileSync(join(webRoot, "../scripts/US_ATLAS.md"))),
    study_date: studyDate, extra, freezing_days: event.threshold,
    tract_outside: tract.outside, flow: tract.best, cut: tract.cut,
    study_outside: fine.outside, study_flow: fine.best, alternate_outside: other.out,
    full_refusal: full.code, repeat_release_refusal: second.code,
    occupied: [start, released, cooled], reset_verified: true, independent_views: true,
  };
}

if (import.meta.main) {
  assert.equal(process.argv.length, 2);
  const registry = checkLocalPolicy();
  const result = verifyExamples(privateBuild());
  assert.equal(checkLocalPolicy(), registry);
  console.log(JSON.stringify(result));
}
