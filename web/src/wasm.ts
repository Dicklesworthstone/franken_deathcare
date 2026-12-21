/**
 * `bun run wasm`: compiles web/wasm and writes the three modules the site runs to web/wasm/pkg/.
 *
 *   engine.wasm    the planning, custody, law and demand kernels, for the figures (no imports)
 *   fdcare.wasm    the project's command line, from its own sources (WASI)
 *   company.wasm   the practice company the command line reads on the site (WASI)
 *
 * Cargo runs on a build host through rch, which copies the artifacts back. The modules are
 * committed, so building or deploying the site needs neither Rust nor a build host.
 */
import { existsSync, mkdirSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { gzipSync } from "bun";

const web = resolve(import.meta.dir, "..");
const repo = resolve(web, "..");
const pkg = join(web, "wasm/pkg");
const target = join(process.env.RCH_TARGET_BASE || process.env.TMPDIR || tmpdir(), "fdcare_web_wasm");
const wasmOpt = Bun.which("wasm-opt");
if (!wasmOpt) throw Error("wasm-opt is not installed (binaryen)");

async function sh(cmd: string[]) {
  console.log(`$ ${cmd.join(" ")}`);
  const code = await Bun.spawn(cmd, { cwd: repo, env: { ...process.env, RCH_REQUIRE_REMOTE: "1" }, stdout: "inherit", stderr: "inherit" }).exited;
  if (code) throw Error(`${cmd[0]} exited with ${code}`);
}

const builds = [
  { package: "engine", triple: "wasm32-unknown-unknown", modules: ["engine"], imports: [] },
  { package: "fdcare-cli", triple: "wasm32-wasip1", modules: ["fdcare", "company"], imports: ["wasi_snapshot_preview1"] },
];
const only = process.argv[2];
// Named one by one, so wasm-opt cannot introduce an instruction the input did not already need.
const features = ["bulk-memory", "bulk-memory-opt", "multivalue", "mutable-globals", "nontrapping-float-to-int", "reference-types", "sign-ext"].map((f) => `--enable-${f}`);
mkdirSync(pkg, { recursive: true });

for (const b of builds.filter((x) => !only || x.package === only)) {
  const cargo = ["cargo", "build", "--release", "-j", "2", "--target", b.triple, "--manifest-path", "web/wasm/Cargo.toml", "-p", b.package];
  await sh([...(Bun.which("rch") ? ["rch", "exec", "--"] : []), "env", `CARGO_TARGET_DIR=${target}`, ...cargo]);
  for (const name of b.modules) {
    const built = join(target, b.triple, "release", `${name}.wasm`);
    if (!existsSync(built)) throw Error(`the build passed but ${built} is missing; did rch copy it back?`);
    const out = join(pkg, `${name}.wasm`);
    await sh([wasmOpt, "-Oz", ...features, "--strip-debug", "--strip-producers", built, "-o", out]);
    const bytes = await Bun.file(out).bytes();
    const foreign = WebAssembly.Module.imports(new WebAssembly.Module(bytes)).filter((i) => !b.imports.includes(i.module));
    if (foreign.length) throw Error(`${name} imports ${JSON.stringify(foreign)}`);
    const kb = (n: number) => `${Math.round(n / 1024).toLocaleString("en-US")} KB`;
    console.log(`${name}.wasm: ${kb(statSync(built).size)} built, ${kb(bytes.length)} optimized, ${kb(gzipSync(bytes).length)} gzipped`);
  }
}
