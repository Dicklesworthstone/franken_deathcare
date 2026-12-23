/** ODR-07. This site can be built and exercised only on an owner machine. */
import { existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { isAbsolute, join, relative, resolve, sep } from "node:path";

export const webRoot = realpathSync(resolve(import.meta.dir, ".."));
export const registryPath = join(webRoot, "../registries/distribution_targets.toml");
export const refusal = {
  code: "FDCARE-REF-259",
  name: "DistributionRiderBlocked",
  exit: 7,
  fix: "Keep internal (ODR-07: internal through M4)",
} as const;

export function denyDistribution(): never {
  console.error(JSON.stringify({ ok: false, refusal }));
  process.exit(refusal.exit);
}

// No registry row, environment setting or local artifact grants permission to publish.
if (import.meta.main) denyDistribution();

export function localOnly(registry: string, destination: string): boolean {
  try {
    const doc = Bun.TOML.parse(registry) as { meta?: { schema?: string }; target?: unknown };
    if (doc.meta?.schema !== "fdcare.distribution_targets/1" ||
        Object.keys(doc).some((key) => key !== "meta" && key !== "target") ||
        (doc.target !== undefined && (!Array.isArray(doc.target) || doc.target.length !== 0))) return false;
    if (destination === "internal-build") return true;
    const url = new URL(destination);
    return url.protocol === "http:" && !url.username && !url.password &&
      ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname);
  } catch {
    return false;
  }
}

const block = "bun src/distribution.ts";
const commands: Record<string, string> = {
  counties: "python3 -I tools/counties.py", deaths: "python3 -I tools/deaths.py",
  outline: "python3 -I tools/outline.py", twin: "python3 -IB tools/twin.py",
  build: "bun src/build.ts", dev: "bun src/build.ts --serve", serve: "bun src/serve.ts",
  share: "bun src/share.ts", stills: "bun src/stills.ts", wasm: "bun src/wasm.ts",
  works: "bun src/works.ts", test: "tsc && bun test src", "verify:owner": "bun src/verify-distribution.ts",
  deploy: block, preview: block, publish: block, prepublishOnly: block,
};

/** Verify the whole entry surface, including lifecycle hooks and named environments. */
export function checkEntrypoints(pkgText: string, configText: string): void {
  const pkg = JSON.parse(pkgText);
  if (pkg.private !== true || pkg.publishConfig !== undefined || pkg.main !== undefined ||
      !pkg.scripts || Object.keys(pkg.scripts).length !== Object.keys(commands).length ||
      Object.entries(commands).some(([key, value]) => pkg.scripts[key] !== value)) {
    throw Error("Unreviewed site script or publication entry");
  }
  const config = Bun.JSONC.parse(configText) as Record<string, unknown>;
  if (Object.keys(config).sort().join(",") !== "build,preview_urls,routes,send_metrics,workers_dev" ||
      config.workers_dev !== false || config.preview_urls !== false || config.send_metrics !== false ||
      !Array.isArray(config.routes) || config.routes.length ||
      JSON.stringify(config.build) !== JSON.stringify({ command: block })) {
    throw Error("The tracked site configuration must have no publisher, assets, routes or public previews");
  }
}

export function checkLocalPolicy(root = webRoot): string {
  const registry = readFileSync(join(root, "../registries/distribution_targets.toml"), "utf8");
  if (!localOnly(registry, "internal-build")) throw Error(refusal.code + " " + refusal.fix);
  checkEntrypoints(readFileSync(join(root, "package.json"), "utf8"), readFileSync(join(root, "wrangler.jsonc"), "utf8"));
  for (const name of ["wrangler.toml", "wrangler.json", ".wrangler/deploy/config.json"]) {
    if (existsSync(join(root, name))) throw Error("Unexpected publisher configuration " + name);
  }
  return registry;
}

export function digest(data: string | Uint8Array): string {
  return new Bun.CryptoHasher("sha256").update(data).digest("hex");
}

export const assetHash = (data: string | Uint8Array) =>
  Bun.hash(data).toString(16).padStart(16, "0").slice(0, 10);

function beneath(root: string, path: string): string {
  const rel = relative(root, path);
  if (!rel || isAbsolute(rel) || rel === ".." || rel.startsWith(".." + sep)) {
    throw Error("Choose a fresh output directory inside web/");
  }
  return rel;
}

/** Refuse linked ancestors too. The final mkdir is exclusive, including for an existing empty output. */
export function freshOutput(root: string, declared?: string): string {
  const base = realpathSync(root);
  const requested = declared ?? ".preview/site-" + Date.now() + "-" + crypto.randomUUID();
  if (!requested || requested.split(/[\\/]/).includes("..")) throw Error("Invalid OUT_DIR");
  const dest = resolve(base, requested);
  const parts = beneath(base, dest).split(sep);
  let parent = base;
  for (const dir of parts.slice(0, -1)) {
    parent = join(parent, dir);
    if (!existsSync(parent)) mkdirSync(parent, { mode: 0o700 });
    if (!lstatSync(parent).isDirectory() || realpathSync(parent) !== parent) throw Error("Unsafe OUT_DIR parent");
  }
  mkdirSync(dest, { mode: 0o700 });
  return dest;
}

export function currentSite(root = webRoot, explicit = process.env.OUT_DIR): string {
  const base = realpathSync(root);
  let path: string;
  if (explicit) {
    path = resolve(base, explicit);
  } else {
    const dir = join(base, ".preview");
    const latest = existsSync(dir) && readdirSync(dir).filter((name) =>
      /^site-\d+-[\da-f-]+$/.test(name) && existsSync(join(dir, name, manifestFile))).sort().at(-1);
    if (!latest) throw Error("Run bun run build or name a verified site with OUT_DIR");
    path = join(dir, latest);
  }
  beneath(base, path);
  if (realpathSync(path) !== path || !lstatSync(path).isDirectory()) throw Error("Invalid local site root");
  return path;
}

export const kernels = ["company", "engine", "fdcare", "works"] as const;
export type Kernel = typeof kernels[number];
const manifestFile = ".owner-site.json";

export function kernelBytes(root: string, name: Kernel): Buffer {
  return readFileSync(join(root, name === "works" ? "works" : "wasm", "pkg", name + ".wasm"));
}

export function moduleName(path: string, bytes: Uint8Array): Kernel | undefined {
  // Inspect every byte stream, including a module loaded indirectly by a worker.
  const magic = bytes[0] === 0 && bytes[1] === 97 && bytes[2] === 115 && bytes[3] === 109;
  if (!magic && !/\.wasm$/i.test(path)) return;
  const expected = kernels.find((name) => path === "assets/" + name + "-" + assetHash(bytes) + ".wasm");
  if (!magic || !expected || !WebAssembly.validate(new Uint8Array(bytes))) throw Error("Unrecognized executable " + path);
  return expected;
}

const siteData = ["commands.json", "counties.json", "find.json", "refusals.json", "twin.bin", "twin.json"];

/** Only the aggregate network and the fields the figures draw may enter the build. */
export function dataName(root: string, path: string, bytes: Buffer): string {
  const name = siteData.find((item) => path === "data/" + item.replace(".", "." + assetHash(bytes) + "."));
  const invalid = () => Error("Unapproved site data " + path);
  if (!name) throw invalid();
  const packed = () => readFileSync(join(root, "data/twin.bin"));
  if (name === "twin.bin") {
    if (!bytes.equals(packed())) throw invalid();
    return name;
  }
  const value = JSON.parse(bytes.toString("utf8"));
  const fields = (obj: object, keys: string) => Object.keys(obj).sort().join(" ") === keys;
  if (name === "twin.json") {
    if (!fields(value, "centers data meta outline") ||
        !fields(value.meta, "bytes cells days fine grid layout listings miles missing residents start stations tracts") ||
        value.data !== "/data/twin." + assetHash(packed()) + ".bin" ||
        value.meta.grid !== 100 || value.meta.fine !== 1000 ||
        !value.meta.layout.every((part: object) => fields(part, "count delta name width")) ||
        value.meta.layout.map((part: {name: string}) => part.name).join(" ") !==
          "tractLat tractLon residents cellLat cellLon cellCounty listings cellCold cellSnow coldLat coldLon snowLat snowLon cold snow") {
      throw invalid();
    }
  } else if (name === "counties.json") {
    if (!fields(value, "deaths height names pop seasons states x y")) throw invalid();
  } else if (!Array.isArray(value) || !value.length || value.some((row) =>
    !Array.isArray(row) || row.some((field) => field !== null && typeof field === "object"))) {
    throw invalid();
  }
  return name;
}

function inventory(root: string, out: string) {
  const files: Record<string, string> = Object.create(null);
  const modules = new Map<Kernel, string>();
  const data = new Set<string>();
  const scan = (dir: string) => {
    for (const file of readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name, "en"))) {
      const full = join(dir, file.name);
      const path = beneath(out, full);
      if (file.isDirectory()) { scan(full); continue; }
      if (!file.isFile()) throw Error("Site cannot contain linked or special files");
      if (path === manifestFile) continue;
      const bytes = readFileSync(full);
      const name = moduleName(path, bytes);
      if (name) {
        if (modules.has(name) || !bytes.equals(kernelBytes(root, name))) throw Error("Unexpected module " + name);
        modules.set(name, path);
      }
      if (path.startsWith("data/")) {
        const name = dataName(root, path, bytes);
        if (data.has(name)) throw Error("Multiple versions of site data " + name);
        data.add(name);
      } else if (!name && !/^(?:_headers|(?:404|index|[a-z]+\/index)\.html|(?:site|home\.[a-f0-9]{10})\.css|site\.js|icon\.svg|sitemap\.xml|robots\.txt|assets\/[\w-]+-[\w-]+\.js|fonts\/[\w-]+(?:\.woff2|-license\.txt)|media\/(?:scene\/[\w-]+\.webp|share\/[\w-]+\.jpg))$/.test(path)) {
        throw Error("Unexpected site asset " + path);
      }
      files[path] = digest(bytes);
    }
  };
  scan(out);
  if (data.size !== siteData.length) throw Error("Incomplete site data");
  const home = readFileSync(join(out, "index.html"), "utf8");
  for (const name of kernels) {
    const path = modules.get(name);
    if (!path || !home.includes('<meta name="wasm-' + name + '" content="/' + path + '">')) {
      throw Error("Missing or unreferenced module " + name);
    }
  }
  return { format: "owner-site/1", files, modules: Object.fromEntries(modules) as Record<Kernel, string> };
}

export function sealSite(root: string, out: string, emitted: Set<string>) {
  const site = inventory(root, out);
  const files = Object.keys(site.files);
  if (files.length !== emitted.size || files.some((name) => !emitted.has(name))) throw Error("Unexpected or missing site files");
  writeFileSync(join(out, manifestFile), JSON.stringify(site), { flag: "wx", mode: 0o600 });
  return site;
}

export function verifiedSite(root: string, out: string) {
  checkLocalPolicy(root);
  const dir = currentSite(root, out);
  const site = inventory(root, dir);
  if (JSON.stringify(site) !== readFileSync(join(dir, manifestFile), "utf8")) {
    throw Error("Local site changed after verification");
  }
  return site;
}
