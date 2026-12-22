/**
 * `bun run works`: compiles web/works, the mechanics behind the site's 3D scenes, and writes
 * web/works/pkg/works.wasm.
 *
 * It needs the FrankenSim export beside this repository (python3 -I web/tools/engine.py). Cargo
 * runs on a build host through rch. The module is committed, so building or deploying the site
 * needs neither Rust, FrankenSim nor a build host. `bun src/works.ts --built` only packs the last
 * build again.
 */
import { existsSync, mkdirSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { gzipSync } from "bun";

const web = resolve(import.meta.dir, "..");
const repo = resolve(web, "..");
const built = join(repo, "target/wasm32-unknown-unknown/release/works.wasm");
const out = join(web, "works/pkg/works.wasm");
const wasmOpt = Bun.which("wasm-opt");
if (!wasmOpt) throw Error("wasm-opt is not installed (binaryen)");

async function sh(cmd: string[]) {
  console.log(`$ ${cmd.join(" ")}`);
  const code = await Bun.spawn(cmd, { cwd: repo, env: { ...process.env, RCH_REQUIRE_REMOTE: "1" }, stdout: "inherit", stderr: "inherit" }).exited;
  if (code) throw Error(`${cmd[0]} exited with ${code}`);
}
if (!process.argv.includes("--built")) {
  if (!existsSync(join(repo, "../franken_deathcare_web_engine/frankensim/Cargo.toml"))) throw Error("FrankenSim is not here yet: python3 -I web/tools/engine.py");
  // FrankenSim asks every build outside its own repository to say who it is for.
  await sh([...(Bun.which("rch") ? ["rch", "exec", "--"] : []), "env", "FRANKENSIM_DEPGRAPH_SALT=franken-deathcare-web", "cargo", "build", "--release", "--target", "wasm32-unknown-unknown", "-j", "2", "--manifest-path", "web/works/Cargo.toml"]);
}
if (!existsSync(built)) throw Error(`${built} is missing; did rch copy it back?`);
mkdirSync(dirname(out), { recursive: true });
const features = ["bulk-memory", "bulk-memory-opt", "multivalue", "mutable-globals", "nontrapping-float-to-int", "reference-types", "sign-ext"].map((f) => `--enable-${f}`);
// FrankenSim's async runtime leaves glue for a browser that nothing here calls. Keep only what can
// be reached from the functions src/scene/works.ts uses.
const wanted = [...(await Bun.file(join(web, "works/src/lib.rs")).text()).matchAll(/extern "C" fn (\w+)/g)].map((m) => m[1]!).concat("memory");
const there = new Set(WebAssembly.Module.exports(new WebAssembly.Module(await Bun.file(built).bytes())).map((e) => e.name));
const missing = wanted.filter((name) => !there.has(name));
if (missing.length) {
  console.log(`The last build is older than web/works/src and lacks ${missing.join(", ")}.`);
  wanted.splice(0, wanted.length, ...wanted.filter((name) => there.has(name)));
}
const scratch = join(tmpdir(), `works-${process.pid}`);
mkdirSync(scratch, { recursive: true });
await Bun.write(join(scratch, "graph.json"), JSON.stringify([{ name: "page", root: true, reaches: wanted }, ...wanted.map((name) => ({ name, export: name }))]));
const metadce = Bun.which("wasm-metadce");
if (!metadce) throw Error("wasm-metadce is not installed (binaryen)");
await sh([metadce, ...features, built, "--graph-file", join(scratch, "graph.json"), "-o", join(scratch, "works.wasm")]);
await sh([wasmOpt, "-O3", ...features, "--strip-debug", "--strip-producers", join(scratch, "works.wasm"), "-o", out]);
const bytes = await Bun.file(out).bytes();
const module = new WebAssembly.Module(bytes);
// What is left of that glue sits in function tables; src/scene/works.ts puts traps there.
const foreign = WebAssembly.Module.imports(module).filter((i) => i.kind !== "function" || !i.module.startsWith("__wbindgen_"));
if (foreign.length) throw Error(`works.wasm imports ${JSON.stringify(foreign)}`);
const kb = (n: number) => `${Math.round(n / 1024).toLocaleString("en-US")} KB`;
console.log(`works.wasm: ${kb(statSync(built).size)} built, ${kb(bytes.length)} optimized, ${kb(gzipSync(bytes).length)} gzipped; exports ${WebAssembly.Module.exports(module).map((e) => e.name).join(" ")}`);
