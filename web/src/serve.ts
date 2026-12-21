/** Serves the built site locally the way the Worker does. PORT and OUT_DIR choose the port and the folder. */
import { existsSync, statSync } from "node:fs";
import { join, normalize, resolve } from "node:path";

export function serve(out: string, port: number) {
  const find = (path: string) => {
    const target = normalize(join(out, decodeURIComponent(path)));
    if (!target.startsWith(out)) return undefined;
    if (existsSync(target) && statSync(target).isFile()) return target;
    const index = join(target, "index.html");
    return existsSync(index) ? index : undefined;
  };
  return Bun.serve({
    port,
    fetch(request) {
      const found = find(new URL(request.url).pathname);
      // The share-image page is set from a string, so its fonts and pictures are cross-origin requests.
      if (found) return new Response(Bun.file(found), { headers: { "access-control-allow-origin": "*", "cache-control": "no-store" } });
      return new Response(Bun.file(join(out, "404.html")), { status: 404, headers: { "content-type": "text/html; charset=utf-8" } });
    },
  });
}

if (import.meta.main) {
  const out = resolve(import.meta.dir, "..", process.env.OUT_DIR ?? "out");
  const server = serve(out, Number(process.env.PORT ?? 8788));
  console.log(`Serving ${out} at http://localhost:${server.port}/`);
}
