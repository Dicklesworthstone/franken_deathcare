import { expect, test } from "bun:test";
import { existsSync, mkdirSync, readFileSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  assetHash, checkEntrypoints, checkLocalPolicy, currentSite, dataName, freshOutput, kernelBytes, kernels,
  localOnly, moduleName, registryPath, verifiedSite, webRoot,
} from "./distribution";

const read = (name: string) => readFileSync(join(webRoot, name), "utf8");
const meta = '[meta]\nschema = "fdcare.distribution_targets/1"\n';
const empty = "target = []\n" + meta;

test("ODR-07 accepts only internal builds and loopback with a valid empty registry", () => {
  for (const registry of [meta, empty, checkLocalPolicy()]) {
    for (const dest of ["internal-build", "http://localhost:6006", "http://127.0.0.1/", "http://[::1]:8975/a"]) {
      expect(localOnly(registry, dest)).toBe(true);
    }
    for (const dest of ["", "publish", "https://preview.invalid", "http://localhost.example", "http://127.0.0.1@preview.invalid",
      "http://guest@localhost/", "http://0.0.0.0:8080", "file:///index.html", "https://localhost/"]) {
      expect(localOnly(registry, dest)).toBe(false);
    }
  }
  for (const registry of ["", "target=[]", "[[", "[meta]\nschema='unknown'", meta + "[[target]]\nchannel='preview'",
    "target={}\n" + meta, meta + "[[targets]]\n", meta + "[[target]]"]) {
    expect(localOnly(registry, "internal-build")).toBe(false);
    expect(localOnly(registry, "https://preview.invalid")).toBe(false);
  }
  expect(readFileSync(registryPath, "utf8")).toBe(checkLocalPolicy());
});

test("alternate scripts, lifecycle hooks and named environments cannot grant distribution", () => {
  const pkg = read("package.json");
  const config = read("wrangler.jsonc");
  checkEntrypoints(pkg, config);
  const base = JSON.parse(pkg);
  for (const key of ["ship", "postbuild", "predeploy", "preview", "deploy", "publish", "prepublishOnly", "build"]) {
    const scripts = { ...base.scripts, [key]: "bun run hidden" };
    expect(() => checkEntrypoints(JSON.stringify({ ...base, scripts }), config)).toThrow();
  }
  expect(() => checkEntrypoints(JSON.stringify({ ...base, private: false }), config)).toThrow();
  for (const changed of [{ env: { staging: {} } }, { routes: ["preview.invalid/*"] }, { workers_dev: true },
    { preview_urls: true }, { main: "worker.js" }, { assets: { directory: "out" } }, { build: { command: "bun run build" } }]) {
    expect(() => checkEntrypoints(pkg, JSON.stringify({ ...Bun.JSONC.parse(config) as object, ...changed }))).toThrow();
  }
});

test("fresh local output preserves an existing tree and excludes lookalike paths and links", () => {
  const box = freshOutput(webRoot, ".preview/controls-" + crypto.randomUUID());
  const root = freshOutput(box, "web");
  expect(() => checkLocalPolicy(root)).toThrow();
  const empty = freshOutput(root, "out");
  expect(() => freshOutput(root, "out")).toThrow();
  expect(() => verifiedSite(webRoot, empty)).toThrow();
  const neighbor = freshOutput(box, "web-archive");
  for (const dir of [empty, neighbor]) {
    const marker = join(dir, "retained");
    writeFileSync(marker, "preserve", { flag: "wx" });
    expect(() => freshOutput(root, dir)).toThrow();
    expect(readFileSync(marker, "utf8")).toBe("preserve");
  }
  mkdirSync(join(root, "inputs"));
  symlinkSync(neighbor, join(root, "inputs/link"));
  for (const path of ["", ".", "../web-archive/new", "inputs/link/new", join(neighbor, "new")]) {
    expect(() => freshOutput(root, path)).toThrow();
  }
  expect(() => currentSite(root, neighbor)).toThrow();
  expect(existsSync(join(neighbor, "new"))).toBe(false);
  const nested = freshOutput(root, "stage/build");
  expect(currentSite(root, nested)).toBe(nested);
});

test("every worker module must be valid and versioned, even when renamed", () => {
  for (const name of kernels) {
    const bytes = kernelBytes(webRoot, name);
    const path = "assets/" + name + "-" + assetHash(bytes);
    expect(moduleName(path + ".wasm", bytes)).toBe(name);
    for (const wrong of [path + ".bin", "assets/" + name + ".wasm", "elsewhere.js", path + "-stale.wasm"]) {
      expect(() => moduleName(wrong, bytes)).toThrow();
    }
  }
  const invalid = Buffer.from([0, 97, 115, 109, 99, 0, 0, 0]);
  expect(() => moduleName("assets/works-" + assetHash(invalid) + ".wasm", invalid)).toThrow();
  expect(() => moduleName("fake.wasm", Buffer.from("text"))).toThrow();
  expect(moduleName("readable.js", Buffer.from("import('./worker.js')"))).toBeUndefined();
});

test("raw site research, even under a fresh aggregate name, cannot join the network download", () => {
  const packed = readFileSync(join(webRoot, "data/twin.bin"));
  const named = (bytes: Buffer, ext: string) => "data/twin." + assetHash(bytes) + "." + ext;
  expect(dataName(webRoot, named(packed, "bin"), packed)).toBe("twin.bin");
  const unknown = Buffer.from("unapproved research");
  const full = Buffer.from(read("data/twin.json"));
  expect(() => dataName(webRoot, named(unknown, "bin"), unknown)).toThrow();
  expect(() => dataName(webRoot, named(full, "json"), full)).toThrow();
  expect(() => dataName(webRoot, "data/twin-check.json", full)).toThrow();
});
