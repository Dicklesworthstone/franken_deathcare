/** Optional loopback UI test. Run after building with the same OUT_DIR and
 * CHROME set to the local executable. Screenshots go in a fresh scratch directory. */
import assert from "node:assert/strict";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium, type Browser, type Locator } from "playwright-core";
import { currentSite } from "./distribution";
import { serve } from "./serve";

const shots = mkdtempSync(join(tmpdir(), "fdcare-scope-"));
const server = serve(currentSite(), 0);
const base = "http://127.0.0.1:" + server.port;
let browser: Browser | undefined;
try {
  browser = await chromium.launch({
    executablePath: process.env.CHROME,
    args: ["--disable-background-networking", "--disable-component-update", "--disable-sync", "--use-angle=metal", "--enable-unsafe-swiftshader"],
    timeout: 180_000,
  });
  const page = await browser.newPage({ viewport: { width: 1360, height: 1024 }, reducedMotion: "reduce", serviceWorkers: "block" });
  page.setDefaultTimeout(150_000);
  const issues: string[] = [];
  page.on("pageerror", (e) => issues.push(e.message));
  page.on("console", (m) => {
    if (m.type() === "error" && /shift|lab|audit|terminal|twin|worker|county/i.test(m.text())) issues.push(m.text());
  });
  await page.route("**/*", (r) => new URL(r.request().url()).origin === base ? r.continue() : r.abort());
  const activate = async (name: string) => {
    const selector = `[data-fig="${name}"]`;
    const el = page.locator(selector);
    await el.evaluate((r) => r.scrollIntoView({ block: "center", behavior: "instant" }));
    await page.locator(selector + "[data-ready]").waitFor({ state: "attached" });
    return el;
  };
  const snap = async (id: string, el: Locator, width: number) => {
    await page.setViewportSize({ width, height: 950 });
    await el.evaluate((r) => r.scrollIntoView({ block: "center", behavior: "instant" }));
    const overflow = await el.evaluate((r) => [
      document.documentElement.scrollWidth - innerWidth, r.scrollWidth - r.clientWidth,
    ]);
    assert.deepEqual(overflow, [0, 0], id);
    // Tall, full-figure captures would include the fixed header midway
    // down the crop. Keep the actual viewport taller than the figure.
    const height = await el.evaluate((r) => r.scrollHeight);
    if (height > 800) {
      await page.setViewportSize({ width, height: height + 180 });
      await el.evaluate((r) => r.scrollIntoView({ block: "center", behavior: "instant" }));
    }
    await el.screenshot({ path: join(shots, id + ".png"), animations: "disabled" });
  };
  console.log("Local captures", shots);
  await page.goto(base + "/company/", { waitUntil: "domcontentloaded" });
  await page.evaluate(() => document.fonts.ready);
  assert.equal(await page.getAttribute("body", "data-start"), "company");
  const shift = await activate("shift");
  const move = async (id: string, want: string) => {
    const button = `[data-move="${id}"]`;
    await shift.locator(button).click();
    await shift.locator(button + "[aria-pressed=true]").waitFor();
    await shift.locator(".verdict").filter({ hasText: want }).waitFor();
    console.log(id, await shift.locator(".v-head").textContent());
  };
  const bays = async (n: number) => assert.equal(await shift.locator(".bay.full").count(), n);
  await bays(3);
  const audit = await activate("audit");
  const check = async (kind: string, good: boolean) => {
    await audit.locator(`[data-check="${kind}"]`).click();
    await audit.locator(good ? ".finding.yes" : ".finding.no").waitFor();
    console.log(kind, await audit.locator(".v-head").textContent());
  };
  await check("verify", true);
  await move("cool-1004", "Refusal 123");
  await bays(3);
  await move("release-1001", "1001 leaves in Sim.");
  await bays(2);
  assert.equal(await audit.locator(".finding.idle").count(), 1);
  const terminal = await activate("terminal");
  const capacity = async (n: number) => {
    const count = await terminal.locator(".ran").count();
    await terminal.locator('.term-starts [data-run="ops capacity show --site S-10"]').click();
    const reply = terminal.locator(".ran").nth(count);
    await reply.locator(".term-meta").waitFor();
    assert.match(await reply.locator("pre").innerText(), new RegExp(`refrigerated +${n} `));
  };
  await capacity(2);
  await move("cool-1004", "1004 is in the cooler.");
  await bays(3);
  await move("countersign-1005", "Custody moves in Sim.");
  await move("release-1001", "Refusal 120");
  await capacity(3);
  const day = await activate("day");
  const schedule = await day.locator("[data-out]").textContent();
  const lab = await activate("lab");
  await lab.locator("[data-seg=mode] [data-v=county]").click();
  await lab.locator("[data-range=extra] input").fill("80");
  await lab.locator("[data-compare]").click();
  await lab.locator("[data-plan]").filter({ hasText: "8,134,704" }).waitFor();
  assert.match(await lab.locator("[data-when]").innerText(), /January 22/);
  assert.equal(await lab.locator("[data-scrub]").inputValue(), "21");
  assert.equal(await lab.locator("[data-range=extra] input").inputValue(), "25");
  assert.equal(await lab.locator(".lab-big b").getAttribute("aria-label"), "73,364,433");
  await bays(3);
  assert.equal(await day.locator("[data-out]").textContent(), schedule);
  await snap("desktop-network", lab.locator(".winter-study"), 1290);
  await snap("mobile-network", lab.locator(".winter-study"), 375);
  await snap("mobile-shift", shift, 375);
  await page.setViewportSize({ width: 1320, height: 900 });
  await shift.locator("[data-restart]").click();
  await shift.locator(".verdict.idle").waitFor();
  await bays(3);
  assert.equal(await lab.locator("[data-scrub]").inputValue(), "21");
  await check("replay", true);
  assert.equal(await audit.locator(".digest").textContent(), await page.locator("[data-proof]").getAttribute("data-proof"));
  await audit.locator("[data-at]").first().click();
  await audit.locator("[data-check=mend]:enabled").waitFor();
  assert.equal(await audit.locator(".finding.idle").count(), 1);
  await check("verify", false);
  await audit.locator("[data-check=mend]").click();
  await audit.locator(".finding.idle").waitFor();
  await check("verify", true);
  await page.locator("[data-find]").first().click();
  await page.locator(".finder input").fill("Two stops");
  const hit = page.locator('.finder a[href="#journey"]').first();
  await hit.waitFor();
  assert.match(await hit.innerText(), /Precomputed study/);
  await page.keyboard.press("Escape");
  await page.goto(base + "/atlas/", { waitUntil: "domcontentloaded" });
  await page.evaluate(() => document.fonts.ready);
  const county = await activate("county");
  const query = county.locator("#county-q");
  const plan = county.locator(".plan");
  const values = plan.locator(".plan-top dd");
  const pick = async (place: string, calls: string, single: string, shared?: string) => {
    await query.fill(place);
    const result = county.getByRole("option", { name: place, exact: true });
    await result.waitFor();
    if (await result.getAttribute("aria-selected") === "true") await query.press("Enter");
    else await result.click();
    await plan.locator(".plan-from").filter({ hasText: place }).waitFor();
    assert.equal(await query.inputValue(), place);
    assert.equal(await query.getAttribute("aria-expanded"), "false");
    assert.equal(await values.first().textContent(), calls);
    assert.equal(await values.last().textContent(), single);
    assert.doesNotMatch(await plan.innerHTML(), /NaN|Infinity|undefined/);
    if (shared === undefined) assert.equal(await plan.locator(".pool, .odds, .year").count(), 0);
    else assert.equal(await plan.locator(".pool .on b").textContent(), shared);
  };
  assert.equal(await values.last().textContent(), "29");
  for (const width of [1290, 375]) {
    await page.setViewportSize({ width, height: 950 });
    await pick("Kalawao County, HI", "0", "0");
    await pick("McPherson County, NE", "0.16", "1", "2");
    await pick("Rankin County, MS", "116.24", "7", "16");
    await pick("Bristol city, VA", "25.6", "4", "6");
    assert.match(await plan.innerText(), /Demand around Jan 16/i);
    assert.equal(await plan.locator(".odds .on span").textContent(), "4");
    await snap("county-" + width, plan, width);
  }
  await query.fill("Los Angeles County, CA");
  await county.getByRole("option", { name: "Los Angeles County, CA", exact: true }).click();
  await plan.locator(".plan-from").filter({ hasText: "Los Angeles County, CA" }).waitFor();
  for (const [key, value] of [["share", "40"], ["days", "14"], ["sites", "12"]] as const) {
    await county.locator(`[data-range=${key}] input`).fill(value);
  }
  await county.locator('[data-seg=target] [data-v="0.05"]').click();
  await plan.getByText("Showing the first 760 of 1,085 bays.", { exact: true }).waitFor();
  assert.equal(await plan.locator(".pool .on b").textContent(), "12,848");
  for (const width of [375, 320, 768, 1024, 1290]) {
    await page.setViewportSize({ width, height: 950 });
    const clipped = await plan.locator(".plan-top div, .plan-top dd, .tile, .odds, .pool p").evaluateAll((nodes) =>
      nodes.filter((n) => n.scrollWidth > n.clientWidth).map((n) => [n.className, n.scrollWidth - n.clientWidth]));
    assert.deepEqual(clipped, [], "County results at " + width);
  }
  await snap("county-large-mobile", plan, 375);
  await page.goto(base + "/", { waitUntil: "domcontentloaded" });
  await snap("home", page.locator(".hero-copy"), 1360);
  await snap("home-mobile", page.locator(".hero-copy"), 375);
  assert.deepEqual(issues, []);
} finally {
  try {
    await browser?.close();
  } finally {
    server.stop(true);
  }
}
