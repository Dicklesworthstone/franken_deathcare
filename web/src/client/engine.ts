/**
 * The project's kernels, compiled to WebAssembly (web/wasm/engine). One module, loaded the first
 * time a figure asks, answering JSON with JSON.
 */
interface Exports {
  memory: WebAssembly.Memory;
  input(length: number): number;
  run(): number;
  output(): number;
}

/** Asks the engine a question. The caller says what shape the answer has. */
export type Ask = <T>(request: object) => T;
let compiled: Promise<WebAssembly.Module> | undefined;
let ready: Promise<Ask> | undefined;

/** Reads a module's address from the page, so its name can carry a hash. */
export const moduleUrl = (name: string) => {
  const url = document.querySelector<HTMLMetaElement>(`meta[name="wasm-${name}"]`)?.content;
  if (!url) throw Error(`The page names no ${name} module`);
  return url;
};
export async function compile(url: string) {
  const response = await fetch(url);
  if (!response.ok) throw Error(`${url} answered ${response.status}`);
  // A proxy that relabels the file would break streaming, so fall back to the bytes.
  return response.headers.get("Content-Type")?.startsWith("application/wasm") ? WebAssembly.compileStreaming(response) : WebAssembly.compile(await response.arrayBuffer());
}

export function bind(module: WebAssembly.Module) {
  const { memory, input, run, output } = new WebAssembly.Instance(module, {}).exports as unknown as Exports;
  const [encoder, decoder] = [new TextEncoder(), new TextDecoder()];
  return <T>(request: object): T => {
    const bytes = encoder.encode(JSON.stringify(request));
    const at = input(bytes.length);
    new Uint8Array(memory.buffer, at, bytes.length).set(bytes);
    const length = run();
    const answer = JSON.parse(decoder.decode(new Uint8Array(memory.buffer, output(), length))) as { error?: string };
    if (answer.error) throw Error(answer.error);
    return answer as T;
  };
}

/** The page and the clock worker share compiled code, but each binds its own memory. */
export function engineModule() {
  return compiled ??= compile(moduleUrl("engine")).catch((error) => {
    compiled = undefined;
    throw error;
  });
}

/** Loads the engine. `ask` is synchronous once it is here: most answers take under a millisecond. */
export function engine() {
  return ready ??= engineModule().then(bind).catch((error) => {
    ready = undefined;
    throw error;
  });
}

/** Runs a request and says how long the kernel took, in milliseconds. */
export function timed<T>(ask: Ask, request: object): [T, number] {
  const from = performance.now();
  const answer = ask<T>(request);
  return [answer, performance.now() - from];
}
