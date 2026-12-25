/** Offline owner check. Test the package entry in an isolated directory without a publisher or credentials. */
import assert from "node:assert/strict";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { Practice } from "./client/practice";
import {
  assetHash, checkEntrypoints, checkLocalPolicy, digest, freshOutput, kernels, localOnly, refusal, webRoot, type Kernel,
} from "./distribution";

const mode = process.argv[2] ?? "--all";
assert(["--all", "--package", "--refusal"].includes(mode) && process.argv.length <= 3);
const registry = checkLocalPolicy();
const box = freshOutput(webRoot, ".preview/owner-check-" + crypto.randomUUID());
const isolated = freshOutput(box, "web");
const out = join(box, "package");
const pkg = readFileSync(join(webRoot, "package.json"), "utf8");
const config = readFileSync(join(webRoot, "wrangler.jsonc"), "utf8");
const identity = {
  role: "owner-local",
  registry_sha256: digest(registry),
  package_sha256: digest(pkg),
  config_sha256: digest(config),
};
const run = (cwd: string, command: string, output: string) => Bun.spawnSync({
  cmd: [process.execPath, "--no-install", "--no-env-file", "run", command],
  cwd,
  env: {
    PATH: dirname(process.execPath), HOME: box, BUN_CONFIG_NO_INSTALL: "1",
    BUN_CONFIG_NO_CLEAR_SCREEN: "1", OUT_DIR: output, CI: "1",
  },
  stdin: "ignore", stdout: "pipe", stderr: "pipe",
});

function guardedRelease() {
  const scripts = { ...JSON.parse(pkg).scripts, ship: "bun run publish-other" };
  assert.throws(() => checkEntrypoints(JSON.stringify({ ...JSON.parse(pkg), scripts }), config));
  assert(!localOnly(registry, "https://preview.invalid"));
  assert(!localOnly(registry + "\n[[target]]\nchannel='web'\n", "internal-build"));
  const misplaced = ["target=[{channel='web'}]", "[[meta.target]]\nchannel='web'", "[meta.targets]\nchannel='web'"];
  const rejected = misplaced.filter((suffix) => {
    const changed = registry + "\n" + suffix + "\n";
    return !localOnly(changed, "internal-build") && !localOnly(changed, "http://127.0.0.1/");
  });
  assert.deepEqual(rejected, misplaced);
  // Only the reviewed command and its source exist in the copy. There is no
  // build script, publisher binary, node_modules, deployment state or token.
  mkdirSync(join(isolated, "src"));
  for (const name of ["package.json", "wrangler.jsonc", "src/distribution.ts"]) {
    writeFileSync(join(isolated, name), readFileSync(join(webRoot, name)), { flag: "wx" });
  }
  checkEntrypoints(readFileSync(join(isolated, "package.json"), "utf8"), readFileSync(join(isolated, "wrangler.jsonc"), "utf8"));
  const inventory = () => readdirSync(isolated, { recursive: true, encoding: "utf8" }).sort().map((path) =>
    path === "src" ? path : digest(readFileSync(join(isolated, path))));
  const before = inventory();
  const blocked = run(isolated, "deploy", out);
  assert.equal(blocked.exitCode, 7);
  assert.equal(blocked.stdout.byteLength, 0);
  const records = blocked.stderr.toString().split("\n").filter(line => line.startsWith("{"));
  assert.equal(records.length, 1);
  const result = JSON.parse(records[0]!);
  assert.deepEqual(result, { ok: false, refusal });
  assert.deepEqual(inventory(), before);
  assert(!existsSync(out));
  assert.equal(checkLocalPolicy(), registry);
  return {
    ...identity, ...result, registry_unchanged: true, output_created: false, extra_script_rejected: true,
    misplaced_targets_rejected: rejected.length,
  };
}

async function packagedSite() {
  const { dataName, verifiedSite } = await import("./site-package");
  const { serve, siteHandler } = await import("./serve");
  const neighbor = freshOutput(box, "web-archive");
  const marker = join(neighbor, "retained");
  writeFileSync(marker, "preserve", { flag: "wx" });
  assert.throws(() => freshOutput(isolated, neighbor));
  assert.throws(() => freshOutput(isolated, join(neighbor, "build")));
  assert.equal(readFileSync(marker, "utf8"), "preserve");
  assert(!existsSync(join(neighbor, "build")));

  const built = run(webRoot, "build", out);
  assert.equal(built.exitCode, 0, "Private packaging failed. Run bun run build to inspect the build errors.");
  const site = verifiedSite(webRoot, out);
  assert.deepEqual(Object.keys(site.modules).sort(), [...kernels]);
  const downloads = Object.keys(site.files).filter(path => path.startsWith("data/")).sort();
  assert.equal(downloads.length, 6);
  const checked: Record<string, string> = {};
  let rejected = 0;
  for (const path of downloads) {
    const bytes = readFileSync(join(out, path));
    const name = dataName(webRoot, path, bytes);
    checked[name] = digest(bytes);
    // The old shape checks accepted each of these altered JSON downloads
    // when the filename was recomputed. Keep the control entirely in memory.
    if (name.endsWith(".json")) {
      const value = JSON.parse(bytes.toString("utf8"));
      if (Array.isArray(value)) value.push(value[0]);
      else if (name === "counties.json") value.seasons.extra = [60, 120];
      else value.centers.push([12345, 45678]);
      const altered = Buffer.from(JSON.stringify(value));
      const renamed = path.replace(assetHash(bytes), assetHash(altered));
      assert.notEqual(renamed, path);
      assert.throws(() => dataName(webRoot, renamed, altered), /Unapproved site data/);
      rejected += 1;
    }
  }
  assert.equal(rejected, 5);
  const again = run(webRoot, "build", out);
  assert.notEqual(again.exitCode, 0);
  assert.match(again.stderr.toString(), /EEXIST|already exists/);
  assert.deepEqual(verifiedSite(webRoot, out), site);

  // xtask's process sandbox denies sockets, including loopback. Exercise the
  // same request handler there and the real HTTP listener in verify:owner.
  const server = mode === "--all" ? serve(out, 0) : undefined;
  try {
    const base = "http://127.0.0.1:" + (server?.port ?? 8788);
    const local = server ? undefined : siteHandler(out);
    const get = async (path: string, headers?: Record<string, string>) => local
      ? local(new Request(base + path, { headers }))
      : fetch(base + path, { headers, redirect: "error", proxy: false, signal: AbortSignal.timeout(120_000) });
    assert.equal((await get("/")).status, 200);
    assert.equal((await get("/.owner-site.json")).status, 404);
    assert.equal((await get("/%2e%2e%2fpackage.json")).status, 404);
    assert.equal((await get("/", { host: "preview.invalid" })).status, 403);
    const load = async (name: Kernel) => {
      const path = site.modules[name];
      const response = await get("/" + path);
      assert.equal(response.status, 200);
      const bytes = new Uint8Array(await response.arrayBuffer());
      const sha256 = digest(bytes);
      assert.equal(sha256, site.files[path]);
      return { bytes, sha256 };
    };
    const company = await load("company");
    const cli = await load("fdcare");
    const engine = await load("engine");
    const works = await load("works");
    const practice = new Practice(new WebAssembly.Module(company.bytes), new WebAssembly.Module(cli.bytes));
    assert(practice.night.records > 0);
    const verify = practice.fdcare(["ledger", "verify", "--json"]);
    assert.equal(verify.code, 0);
    const ledger = JSON.parse(verify.out);
    assert.equal(ledger.status, "ok");
    assert.equal(ledger.world.kind, "sim");
    assert.equal(ledger.world.instance, "W-night");
    assert.equal(ledger.world.tenant, "operator-night");
    const cells = ledger.data.cells as { record_count: string }[];
    const records = cells.reduce((sum, cell) => sum + Number(cell.record_count), 0);
    assert.equal(records, practice.night.records);
    assert.equal(records, 72);
    const replay = practice.fdcare(["replay", practice.night.cert]);
    assert.equal(replay.code, 0);
    assert(replay.out.includes(practice.night.output));
    const checkedReplay = practice.fdcare(["replay", practice.night.cert, "--json"]);
    assert.equal(checkedReplay.code, 0);
    const result = JSON.parse(checkedReplay.out);
    assert.equal(result.status, "ok");
    assert.deepEqual(result.world, ledger.world);
    assert.equal(result.data.result, "match");
    assert.equal(result.data.certificate, practice.night.cert);
    assert.equal(result.data.anchor_is_current, true);
    assert.equal(result.data.replayed_records, String(records));
    assert.equal(result.data.output, practice.night.output);
    const hidden = "assets/worker-undeclared.js";
    writeFileSync(join(out, hidden), readFileSync(join(out, site.modules.engine)), { flag: "wx" });
    assert.throws(() => verifiedSite(webRoot, out), /Unrecognized executable/);
    assert.equal((await get("/" + hidden)).status, 404);
    assert.equal(checkLocalPolicy(), registry);
    return {
      ...identity, ok: true, registry_unchanged: true, loopback_only: true, raw_research_absent: true,
      downloads_checked: downloads.length, changed_json_rejected: rejected, downloads: checked,
      preview_transport: server ? "loopback-http" : "offline-handler",
      retained_outputs: true, renamed_module_rejected: true, modules: Object.keys(site.modules).sort().join(","),
      company_sha256: company.sha256, cli_sha256: cli.sha256, engine_sha256: engine.sha256, works_sha256: works.sha256,
      site_sha256: digest(JSON.stringify(site)), ledger_records: records,
      replay_matches: true, replay_output: result.data.output,
    };
  } finally {
    await server?.stop(true);
  }
}

const denial = mode === "--package" ? undefined : guardedRelease();
if (mode === "--refusal") {
  assert(denial, "The refusal probe must run before reporting its exit");
  console.log(JSON.stringify(denial));
  process.exit(denial.refusal.exit);
}
const packaged = await packagedSite();
console.log(JSON.stringify(denial ? { ...packaged, blocked: denial } : packaged));
