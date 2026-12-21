/** The project's compiled kernels, run while the site is built: the page's first state comes from the same code the reader's browser runs. */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { bind } from "./client/engine";
import { Practice, type Night } from "./client/practice";

const pkg = resolve(import.meta.dir, "../wasm/pkg");
export const modules = ["engine", "company", "fdcare"] as const;
export const moduleBytes = (name: (typeof modules)[number]) => readFileSync(join(pkg, `${name}.wasm`));
const compiled = (name: (typeof modules)[number]) => new WebAssembly.Module(moduleBytes(name));

export const ask = bind(compiled("engine"));
/** The practice company, with its command line. */
export const company = () => new Practice(compiled("company"), compiled("fdcare"));
export const night: Night = company().night;
