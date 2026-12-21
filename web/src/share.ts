/**
 * Renders the share images: media/share/<id>.jpg (1200x630, Open Graph) and <id>-wide.jpg (1200x600, X)
 * for the overview and each chapter. A card is the chapter's headline beside a photograph of one of its
 * figures, taken from the built site after the card's steps have run.
 *
 *   bun run build && bun src/share.ts [ids...]
 *
 * CHROME names the browser binary. SHARE_OUT picks another folder while a card is being designed.
 */
import { existsSync, mkdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium, type Page } from "playwright-core";
import { chapters } from "./home";
import { escape, mark, origin } from "./layout";
import { title, type Card } from "./parts";
import { serve } from "./serve";

const root = resolve(import.meta.dir, "..");
const site = join(root, "out");
const into = resolve(root, process.env.SHARE_OUT ?? "media/share");
const chrome = process.env.CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const only = new Set(process.argv.slice(2));
if (!existsSync(join(site, "index.html"))) throw Error(`${site} has no build: run \`bun run build\` first.`);
mkdirSync(into, { recursive: true });

interface Job {
  id: string;
  label: string;
  headline: string;
  card: Card;
}
const jobs: Job[] = [
  {
    id: "home",
    label: "Open source, in development",
    headline: "AI agents that can run a funeral company *but can’t sign for the dead*.",
    card: { figure: "lights", crop: ".still", line: "One light per US county, as bright as the number of residents who died there in a year." },
  },
  ...chapters.map((c) => ({ id: c.id, label: `${c.number}  ${c.label}`, headline: c.card.headline ?? c.title, card: c.card })),
].filter((j) => !only.size || only.has(j.id));

const html = (j: Job, base: string, shot: string) => `<!doctype html><html><head><meta charset="utf-8"><style>
@font-face{font-family:Display;src:url(${base}/fonts/serif-latin.woff2);font-weight:200 900}
@font-face{font-family:Inter;src:url(${base}/fonts/inter-latin.woff2);font-weight:100 900}
*{box-sizing:border-box;margin:0}
body{position:relative;width:1200px;height:100vh;overflow:hidden;background:#0b0c0e;color:#f2ede2;font:400 23px/1.45 Inter;-webkit-font-smoothing:antialiased}
.shot{position:absolute;left:606px;top:62px;width:700px;border:1px solid rgb(236 226 206/.2);border-radius:18px;background:#14171a;padding:26px;overflow:hidden}
.shot img{display:block;width:100%}
.home .shot{left:492px;top:62px;width:730px;padding:0;border:0;background:none}
.text{position:absolute;left:62px;top:52px;bottom:50px;width:500px;display:flex;flex-direction:column}
.home .text{width:430px}
.brand{display:flex;align-items:center;gap:13px;font:600 25px/1 Display}
.brand svg{width:40px;height:40px}
.brand path{fill:none;stroke:#f2ede2;stroke-width:1.9;stroke-linecap:round}
.brand .light{fill:#f2b45c;stroke:none}
.label{margin-top:auto;padding-top:26px;font-weight:600;font-size:20px;color:#ffd596;white-space:pre}
h1{margin-top:14px;font:480 64px/1.05 Display;letter-spacing:-.024em;text-wrap:balance}
h1 em{font-style:normal;color:#f2b45c}
.line{margin-top:20px;color:#cfc9bc}
.url{margin-top:auto;padding-top:20px;font-weight:550;font-size:20px;color:#a8a295}
</style></head><body class="${j.id}"><div class="shot"><img src="${shot}" alt=""></div>
<div class="text"><p class="brand">${mark}FrankenDeathcare</p><p class="label">${escape(j.label)}</p><h1>${title(j.headline)}</h1><p class="line">${escape(j.card.line)}</p><p class="url">${new URL(origin).host}${j.id === "home" ? "" : `/${j.id}`}</p></div></body></html>`;

/** Lowers the headline's size until the column fits its height and no word is wider than it. */
const fit = async (page: Page) => {
  await page.evaluate(async () => {
    await Promise.all([document.fonts.load("480 64px Display"), document.fonts.load("400 23px Inter")]);
    const text = document.querySelector<HTMLElement>(".text")!;
    const h = document.querySelector("h1")!;
    for (let size = 64; size >= 38; size -= 2) {
      h.style.fontSize = `${size}px`;
      if (text.scrollHeight <= text.clientHeight && h.scrollWidth <= h.clientWidth && h.offsetHeight <= size * 1.05 * 5.2) break;
    }
  });
};

const server = serve(site, 0);
const browser = await chromium.launch({ executablePath: chrome });
const failures: string[] = [];
try {
  const base = `http://localhost:${server.port}`;
  const page = await browser.newPage({ viewport: { width: 760, height: 1000 }, deviceScaleFactor: 2 });
  const card = await browser.newPage({ viewport: { width: 1200, height: 630 } });
  await page.goto(`${base}/`, { waitUntil: "networkidle" });
  await page.addStyleTag({ content: ".top, .skip { visibility: hidden } .people { grid-template-columns: repeat(26, 1fr) !important }" });
  for (const j of jobs) {
    try {
      const figure = page.locator(`[data-fig="${j.card.figure}"]`).first();
      await figure.scrollIntoViewIfNeeded();
      await page.waitForFunction((f) => document.querySelector(`[data-fig="${f}"]`)?.hasAttribute("data-ready"), j.card.figure, { timeout: 15_000 });
      for (const step of j.card.steps ?? []) {
        if ("click" in step) await figure.locator(step.click).first().click();
        else if ("fill" in step) await figure.locator(step.fill[0]).first().fill(step.fill[1]);
        else await page.waitForTimeout(step.wait);
      }
      await page.waitForTimeout(1000);
      const png = await figure.locator(j.card.crop ?? ".fig-body").first().screenshot();
      const shot = `data:image/png;base64,${png.toString("base64")}`;
      const sizes: string[] = [];
      for (const [name, height] of [[j.id, 630], [`${j.id}-wide`, 600]] as const) {
        await card.setViewportSize({ width: 1200, height });
        await card.setContent(html(j, base, shot), { waitUntil: "networkidle" });
        await fit(card);
        const path = join(into, `${name}.jpg`);
        await card.screenshot({ path, type: "jpeg", quality: 88 });
        sizes.push(`${Math.round(statSync(path).size / 1024)} KB`);
      }
      console.log(`${j.id.padEnd(10)} ${sizes.join(", wide ")}`);
    } catch (error) {
      failures.push(`${j.id}: ${error instanceof Error ? error.message.split("\n")[0] : String(error)}`);
    }
  }
} finally {
  await browser.close();
  server.stop(true);
}
if (failures.length) {
  console.error(`share: failed\n  ${failures.join("\n  ")}`);
  process.exit(1);
}
