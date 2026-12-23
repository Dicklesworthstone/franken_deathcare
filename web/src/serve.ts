/** Serve only the files verified for this private build on IPv4 loopback. */
import { readFileSync, realpathSync } from "node:fs";
import { join } from "node:path";
import { checkLocalPolicy, currentSite, denyDistribution, digest, localOnly, webRoot } from "./distribution";
import { verifiedSite } from "./site-package";

export function siteHandler(out: string) {
  const root = currentSite(webRoot, out);
  const { files } = verifiedSite(webRoot, root);
  const registry = checkLocalPolicy();
  return (request: Request): Response => {
    const host = request.headers.get("host");
    if (host && !localOnly(registry, "http://" + host)) return new Response(null, { status: 403 });
    if (!localOnly(registry, request.url)) return new Response(null, { status: 403 });
    if (!["GET", "HEAD"].includes(request.method)) return new Response(null, { status: 405 });
    let path: string;
    try {
      path = decodeURIComponent(new URL(request.url).pathname).replace(/^\/+/, "");
    } catch {
      return new Response(null, { status: 400 });
    }
    if (path.split(/[\\/]/).some(p => p === ".." || p.startsWith("."))) return new Response(null, { status: 404 });
    const name = Object.hasOwn(files, path) ? path : join(path, "index.html");
    const found = Object.hasOwn(files, name);
    const asset = found ? name : "404.html";
    const file = join(root, asset);
    try {
      if (realpathSync(file) !== file) throw Error("Linked asset");
      const data = readFileSync(file);
      if (digest(data) !== files[asset]) throw Error("Changed asset");
      const headers = new Headers({ "content-type": Bun.file(file).type, "cache-control": "no-store" });
      // A share-image render starts with an opaque local document.
      if (request.headers.get("origin") === "null" && /^(fonts|media)\//.test(asset)) {
        headers.set("access-control-allow-origin", "null");
      }
      return new Response(request.method === "HEAD" ? null : data, { headers, status: found ? 200 : 404 });
    } catch {
      return new Response("Build changed. Rebuild locally.", { status: 409 });
    }
  };
}

export function serve(out: string, port: number) {
  return Bun.serve({ hostname: "127.0.0.1", port, fetch: siteHandler(out) });
}

if (import.meta.main) {
  if (process.argv.length > 2) denyDistribution();
  const out = currentSite();
  const server = serve(out, Number(process.env.PORT ?? 8788));
  console.log("Serving " + out + " at http://127.0.0.1:" + server.port + "/");
}
