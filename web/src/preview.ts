/**
 * Photographs one model on its own, to look at it closely while building it.
 *
 *   CHROME=/path/to/chrome bun src/preview.ts <exhibit>[:camera,camera…][@sun] [seconds] [width] [name]
 *
 * `all` takes every camera, and several pictures are also laid out together in <name>-sheet.png if
 * ImageMagick is installed. `@sun` moves the sun of an outdoor exhibit: 24 is mid-morning, 2
 * sunset, -5 dusk, -14 night. The exhibits and their cameras are in scene/gallery.ts. Pictures go
 * to web/.preview/<name>-<camera>.png; the name is the exhibit's unless one is given.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium } from "playwright-core";

const root = resolve(import.meta.dir, "..");
const [which = "surfaces", seconds = "0", width = "1400", called] = process.argv.slice(2);
const [shown = "", sun] = which.split("@");
const [name, cameras] = shown.split(":");
const entry = `import { photograph } from ${JSON.stringify(join(root, "src/scene/gallery.ts"))};
window.photograph = photograph;`;
const bundle = await Bun.build({
  entrypoints: ["virtual:preview"],
  target: "browser",
  plugins: [
    {
      name: "preview",
      setup(b) {
        b.onResolve({ filter: /^virtual:preview$/ }, () => ({ path: "preview", namespace: "preview" }));
        b.onLoad({ filter: /.*/, namespace: "preview" }, () => ({ contents: entry, loader: "js", resolveDir: root }));
      },
    },
  ],
});
if (!bundle.success) throw new AggregateError(bundle.logs, "The gallery did not bundle");
const browser = await chromium.launch({ executablePath: process.env.CHROME, args: ["--use-angle=metal", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage();
page.on("pageerror", (e) => console.error(e.message));
page.on("console", (m) => console.log(m.text()));
await page.setContent("<!doctype html><body></body>");
await page.addScriptTag({ content: await bundle.outputs[0]!.text(), type: "module" });
await page.waitForFunction("window.photograph");
const works = Bun.file(join(root, "works/pkg/works.wasm"));
const module = (await works.exists()) ? Buffer.from(await works.arrayBuffer()).toString("base64") : "";
const shot = await page.evaluate(
  (o) => (window as unknown as { photograph(o: unknown): Promise<{ pictures: [string, string][]; report: string }> }).photograph(o),
  { name, cameras: cameras?.split(",") ?? [], sun: sun === undefined ? undefined : Number(sun), seconds: Number(seconds), width: Number(width), module },
);
await browser.close();
const out = join(root, ".preview");
mkdirSync(out, { recursive: true });
const start = called ?? `${name}${sun === undefined ? "" : `-${sun}`}`;
const paths = shot.pictures.map(([view, url]) => {
  const path = join(out, `${start}-${view}.png`);
  writeFileSync(path, Buffer.from(url.slice(url.indexOf(",") + 1), "base64"));
  return path;
});
const magick = Bun.which("magick");
if (paths.length > 1 && magick) {
  const sheet = join(out, `${start}-sheet.png`);
  await Bun.spawn([magick, "montage", ...paths, "-tile", `${Math.ceil(Math.sqrt(paths.length))}x`, "-geometry", "900x+2+2", `PNG24:${sheet}`], { stderr: "ignore" }).exited;
  paths.push(sheet);
}
console.log(`${paths.join("\n")}\n${shot.report}`);
