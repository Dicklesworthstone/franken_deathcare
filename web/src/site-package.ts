/** Only a package reconstructed from the approved local sources may be
 * served. The distribution refusal stays independent of site rendering. */
import { readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  assetHash, beneath, checkLocalPolicy, currentSite, digest, kernelBytes, kernels, manifestFile,
  moduleName, webRoot, type Kernel,
} from "./distribution";
import { matchesDownload } from "./site-data";

const siteData = ["commands.json", "counties.json", "find.json", "refusals.json", "twin.bin", "twin.json"];

/** Only the aggregate network and the fields the figures draw may enter the build. */
export function dataName(root: string, path: string, bytes: Buffer): string {
  const name = siteData.find((item) => path === "data/" + item.replace(".", "." + assetHash(bytes) + "."));
  const invalid = () => Error("Unapproved site data " + path);
  if (realpathSync(root) !== webRoot || !name || !matchesDownload(path, bytes)) throw invalid();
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
