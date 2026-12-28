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
    if (m.type() === "error" && /shift|lab|audit|terminal|twin|worker|county|cooler|clock|wait|nowcast|phrases|preneed|trust|Figure (day|desk|trade|schedules)\b/i.test(m.text())) issues.push(m.text());
  });
  let blockedCompany = "";
  let denied = 0;
  let held: { url: string; until: Promise<void>; deny?: boolean } | undefined;
  // The company is requested by a worker. Give every request exactly one
  // route, including the real engine downloads that wait on a user edit.
  await page.context().route("**/*", async (route) => {
    const url = route.request().url();
    if (new URL(url).origin !== base) return route.abort();
    if (url === blockedCompany) {
      denied++;
      return route.abort("failed");
    }
    if (url === held?.url) {
      const pending = held;
      await pending.until;
      if (pending.deny) return route.abort("failed");
    }
    return route.continue();
  });
  const activate = async (name: string) => {
    const selector = `[data-fig="${name}"]`;
    const el = page.locator(selector);
    await el.evaluate((r) => r.scrollIntoView({ block: "center", behavior: "instant" }));
    await page.locator(selector + "[data-ready]").waitFor({ state: "attached" });
    return el;
  };
  const snap = async (id: string, el: Locator, width: number) => {
    // Off-screen chapters initially use estimated heights. As they acquire
    // their real heights the page holds the figure still in the viewport,
    // but its document coordinates (used by Chromium for the crop) change.
    await page.waitForFunction(() => !document.querySelector("html.skim main > .chapter:not(.whole)"));
    const frame = async (height: number) => {
      await page.setViewportSize({ width, height });
      await el.evaluate(async (r) => {
        // Give responsive and lazily laid-out sections above the target a
        // paint after resizing, then center it using the new geometry.
        const paint = () => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));
        const center = () => r.scrollIntoView({ block: "center", behavior: "instant" });
        await paint();
        center();
        await paint();
        center();
        await paint();
      });
      const overflow = await el.evaluate((r) => [
        document.documentElement.scrollWidth - innerWidth, r.scrollWidth - r.clientWidth,
      ]);
      assert.deepEqual(overflow, [0, 0], id);
    };
    await frame(950);
    // Tall, full-figure captures would include the fixed header midway
    // down the crop. Keep the actual viewport taller than the figure.
    const height = await el.evaluate((r) => r.scrollHeight);
    if (height > 800) await frame(height + 180);
    const bounds = () => el.evaluate((r) => {
      const box = r.getBoundingClientRect();
      return {
        visible: box.top >= 0 && box.bottom <= innerHeight && box.left >= 0 && box.right <= innerWidth,
        rect: [box.left + scrollX, box.top + scrollY, box.width, box.height],
      };
    });
    const before = await bounds();
    assert(before.visible, `${id} falls outside the capture`);
    await el.screenshot({ path: join(shots, id + ".png"), animations: "disabled" });
    const after = await bounds();
    assert(after.visible, `${id} moved outside the capture`);
    assert.deepEqual(after.rect, before.rect, `${id} moved during capture`);
  };
  console.log("Local captures", shots);
  await page.goto(base + "/company/", { waitUntil: "domcontentloaded" });
  await page.evaluate(() => document.fonts.ready);
  assert.equal(await page.getAttribute("body", "data-start"), "company");
  // Release the opening chapter's scroll hold as a reader would. Otherwise
  // a late layout change can drag the audit out of view before it mounts.
  await page.mouse.wheel(0, 1);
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
    // Verify and replay can both be green. The controls stay disabled until
    // the worker has answered and the new finding has replaced the old one.
    await audit.locator(`[data-check="${kind}"]:enabled`).waitFor();
    await audit.locator(good ? ".finding.yes" : ".finding.no").waitFor();
    console.log(kind, await audit.locator(".v-head").textContent());
  };
  await check("verify", true);
  const tagHold = shift.locator(".bay.full").nth(2).locator(".soul.no");
  assert.equal(await tagHold.locator("b").innerText(), "1003");
  assert.equal(await tagHold.locator("span").textContent(), "Tag mismatch under review");
  const accepted = () => shift.locator("[data-link]").evaluateAll((links) => links.map((el) => el.getAttribute("aria-label")));
  const beforeRefusal = await accepted();
  assert.equal(beforeRefusal.length, 36);
  assert(beforeRefusal.some((entry) => entry?.includes("Bay 3 reads the wrong tag")));
  await move("release-1003", "Refusal 129");
  assert.match(await shift.locator(".verdict").innerText(), /resolve the identity report, then verify the tag again/);
  assert.deepEqual(await accepted(), beforeRefusal);
  await bays(3);
  await move("cool-1004", "Refusal 123");
  await bays(3);
  const terminal = await activate("terminal");
  const replies = terminal.locator(".ran");
  const readReply = async (action: Locator, exit: number) => {
    const count = await replies.count();
    await action.click();
    const reply = replies.nth(count);
    await reply.locator(".term-meta").waitFor();
    assert.equal(await reply.locator(".term-meta b").innerText(), "exit " + exit);
    assert.equal(await replies.count(), count + 1);
    assert.doesNotMatch(await reply.innerText(), /cu1:/);
    return reply;
  };
  const listed = replies.first().getByRole("button", { name: "fdcare case show C-1-1003", exact: true }).first();
  const command = await listed.getAttribute("data-run");
  assert(command && command.includes("--world sim:W-night --limit 16 --cursor cu1:"));
  const checkHolds = async (reply: Locator) => {
    const text = await reply.locator("pre").innerText();
    assert.match(text, /D-77 identity_mismatch \(clears on DiscrepancyClosed\)/);
    assert.match(text, /TAG-U-1003 identity_token_mismatch \(clears on IdentityVerified\(stage 2\)\)/);
  };
  const heldCase = await readReply(listed, 0);
  await checkHolds(heldCase);
  const prompt = terminal.locator("form input");
  const submit = terminal.locator("form button");
  const nextPage = (reply: Locator) => reply.getByRole("button", { name: "Next page", exact: true });
  await prompt.fill("case board --focus custody --limit 1");
  const board = await readReply(submit, 0);
  const pageCommand = await nextPage(board).getAttribute("data-run");
  assert(pageCommand && pageCommand.startsWith("case board --focus custody --world sim:W-night --limit 1 --cursor cu1:"));
  const second = await readReply(nextPage(board), 0);
  assert.notEqual(await nextPage(second).getAttribute("data-run"), pageCommand);
  const lastPage = await readReply(nextPage(second), 0);
  assert.equal(await nextPage(lastPage).count(), 0);
  const rows = await Promise.all([board, second, lastPage].map((reply) => reply.locator("pre").innerText()));
  const heldRow = rows.flatMap((text) => text.split("\n")).find((line) => line.startsWith("C-1-1003 "));
  assert(heldRow);
  assert.match(heldRow, /hold: D-77 identity_mismatch/);
  assert.match(heldRow, /hold: TAG-U-1003 identity_token_mismatch/);
  await move("release-1001", "1001 leaves in Sim.");
  await bays(2);
  assert.equal(await audit.locator(".finding.idle").count(), 1);
  // The original reply is still in the terminal. Reusing its page after
  // the ledger changes must refuse, including when recalled with ArrowUp.
  const stale = await readReply(listed, 2);
  assert.match(await stale.locator("pre").innerText(), /FDCARE-REF-346.*stale custody cursor/s);
  await prompt.press("ArrowUp");
  assert.equal(await prompt.inputValue(), command);
  await page.setViewportSize({ width: 375, height: 950 });
  const again = await readReply(terminal.locator("form button"), 2);
  assert.match(await again.locator("pre").innerText(), /FDCARE-REF-346/);
  await snap("terminal-stale-mobile", terminal, 375);
  const refresh = again.getByRole("button", { name: "Read the current case" });
  assert(await refresh.evaluate((el) => {
    const screen = el.closest("[data-screen]")!;
    const bounds = screen.getBoundingClientRect();
    const button = el.getBoundingClientRect();
    return screen.scrollWidth === screen.clientWidth && button.top >= bounds.top && button.bottom <= bounds.bottom;
  }), "The current-case button must fit inside the mobile terminal");
  const current = await readReply(refresh, 0);
  await checkHolds(current);
  const refreshed = await readReply(terminal.locator('.term-starts [data-run="next"]'), 4);
  const fresh = refreshed.getByRole("button", { name: "fdcare case show C-1-1003", exact: true }).first();
  assert.notEqual(await fresh.getAttribute("data-run"), command);
  const linked = await readReply(fresh, 0);
  assert.equal(await linked.locator("pre").innerText(), await current.locator("pre").innerText());
  const expired = await readReply(nextPage(board), 2);
  assert.match(await expired.locator("pre").innerText(), /FDCARE-REF-346.*stale custody cursor/s);
  await prompt.press("ArrowUp");
  assert.equal(await prompt.inputValue(), pageCommand);
  const restart = expired.getByRole("button", { name: "Read the first page again" });
  assert.equal(await restart.getAttribute("data-run"), "case board --focus custody --world sim:W-night --limit 1");
  const firstPage = await readReply(restart, 0);
  const newPage = await nextPage(firstPage).getAttribute("data-run");
  assert(newPage && newPage !== pageCommand);
  const screen = terminal.locator("[data-screen]");
  assert(await screen.evaluate((el) => el.scrollWidth === el.clientWidth));
  const touchTarget = async (action: Locator) => assert(await action.evaluate((button) => {
    const screen = button.closest("[data-screen]")?.getBoundingClientRect();
    const rect = button.getBoundingClientRect();
    return screen && rect.width >= 44 && rect.height >= 44
      && rect.top >= screen.top && rect.bottom <= screen.bottom
      && rect.left >= screen.left && rect.right <= screen.right;
  }), `Expected a visible 44px touch target in the mobile terminal for ${await action.innerText()}`);
  const touchPage = (reply: Locator) => touchTarget(nextPage(reply));
  await touchPage(firstPage);
  const flags = firstPage.locator(".term-flag");
  assert.deepEqual(await flags.allTextContents(), ["--focus", "--world", "--limit"]);
  assert(await flags.evaluateAll((flags) => flags.every((flag) => {
    const range = document.createRange();
    range.selectNodeContents(flag);
    return range.getClientRects().length === 1;
  })), "Each flag fits on one line");
  await snap("board-pages-mobile", terminal, 375);
  await readReply(nextPage(firstPage), 0);

  const selected = "--limit=1 --focus=custody -- case board";
  const typed = "--cursor=" + pageCommand.split(" --cursor ")[1] + " " + selected;
  await prompt.fill(typed);
  const oldPage = await readReply(submit, 2);
  assert.equal(await nextPage(oldPage).count(), 0);
  await prompt.press("ArrowUp");
  assert.equal(await prompt.inputValue(), typed);
  const retry = oldPage.getByRole("button", { name: "Read the first page again" });
  assert.equal(await retry.getAttribute("data-run"), selected);
  const same = await readReply(retry, 0);
  assert.equal(await nextPage(same).getAttribute("data-run"), newPage);
  assert.deepEqual(await same.locator(".term-flag").allTextContents(), ["--limit", "--focus"]);
  await touchPage(same);
  await readReply(nextPage(same), 0);

  // Explicit JSON stays copyable, including the entire cursor. The snapshot
  // can also suggest a case, which must not become our second page.
  const snapshot = async (action: Locator) => {
    const count = await replies.count();
    await action.click();
    const reply = replies.nth(count);
    await reply.locator(".term-meta").waitFor();
    assert.equal(await reply.locator(".term-meta b").innerText(), "exit 0");
    assert.equal(await reply.locator("pre button").count(), 0);
    const frame = JSON.parse(await reply.locator("pre").innerText());
    assert.equal(frame.verb, "ops snapshot");
    assert.equal(await nextPage(reply).getAttribute("data-run"),
      "ops snapshot --world sim:W-night --json --limit 1 --cursor " + frame.page.next_cursor);
    assert(await screen.evaluate((el) => el.scrollWidth === el.clientWidth));
    return { reply, page: frame.page };
  };
  await prompt.fill("ops snapshot --limit 1 --json");
  const one = await snapshot(submit);
  const two = await snapshot(nextPage(one.reply));
  assert.equal(two.page.cursor, one.page.next_cursor);
  console.log("Custody pages, stale selection recovery and copyable JSON snapshot navigation passed at 375px");
  await prompt.fill("capabilities");
  const directory = await readReply(submit, 0);
  await touchPage(directory);
  assert.equal(await nextPage(directory).getAttribute("data-run"), "capabilities --cursor 50 --limit 50 --world sim:W-night");
  const catalog = await readReply(nextPage(directory), 0);
  const listing = await catalog.locator("pre").innerText();
  assert.match(listing, /forecast due \[available\]/);
  assert.match(listing, /FDCARE-REF-100/);
  await snap("directory-mobile", terminal, 375);
  await prompt.fill("ask list --repo frankensim --json");
  const requests = await readReply(submit, 0);
  await touchPage(requests);
  const firstRequests = JSON.parse(await requests.locator("pre").innerText());
  assert.equal(firstRequests.data.ask.asks.length, 24);
  assert.equal(await nextPage(requests).getAttribute("data-run"),
    "ask list --repo frankensim --limit 50 --cursor " + firstRequests.page.next_cursor + " --world sim:W-night --json");
  const rest = await readReply(nextPage(requests), 0);
  const remaining = JSON.parse(await rest.locator("pre").innerText());
  assert.equal(remaining.page.cursor, firstRequests.page.next_cursor);
  assert.equal(remaining.data.ask.repo, "frankensim");
  assert.deepEqual(remaining.data.ask.asks.map((a: { id: string }) => a.id), ["UA-FSIM-25a", "UA-FSIM-25b", "UA-FSIM-26", "UA-FSIM-27"]);
  assert.equal(await nextPage(rest).count(), 0);
  await prompt.fill("--json --repo=frankensim --world=sim:W-night --limit=50 -- ask list");
  const alternate = await readReply(submit, 0);
  assert.equal(await nextPage(alternate).getAttribute("data-run"), await nextPage(requests).getAttribute("data-run"));
  const secondSet = await readReply(nextPage(alternate), 0);
  assert.equal(await secondSet.locator("pre").innerText(), await rest.locator("pre").innerText());
  await prompt.fill("robot-docs refusals --json");
  const refusalList = await readReply(submit, 0);
  await touchPage(refusalList);
  const firstCodes = JSON.parse(await refusalList.locator("pre").innerText());
  assert.equal(firstCodes.data.robot_docs.items.length, 30);
  assert.equal(firstCodes.page.next_cursor, "30");
  const nextCodes = await nextPage(refusalList).getAttribute("data-run");
  assert.equal(nextCodes, "robot-docs refusals --cursor 30 --limit 30 --world sim:W-night --json");
  const moreCodes = await readReply(nextPage(refusalList), 0);
  const later = JSON.parse(await moreCodes.locator("pre").innerText());
  assert.equal(later.page.cursor, firstCodes.page.next_cursor);
  assert.equal(later.data.robot_docs.page_offset, "30");
  assert.deepEqual(later.data.robot_docs.tombstones, firstCodes.data.robot_docs.tombstones);
  assert(Number(later.data.robot_docs.items[0].code) > Number(firstCodes.data.robot_docs.items.at(-1).code));
  const totalCodes = Number(later.data.robot_docs.active_count);
  await prompt.fill("robot-docs refusals --json --limit=1000 --cursor=" + (totalCodes - 45));
  const lastCodes = await readReply(submit, 0);
  assert.equal(JSON.parse(await lastCodes.locator("pre").innerText()).data.robot_docs.items.length, 45);
  assert.equal(await nextPage(lastCodes).count(), 0);
  console.log("Refusal catalogue navigation, separate retired codes and the final capped page passed at 375px");
  assert(await screen.evaluate((el) => el.scrollWidth === el.clientWidth));
  console.log("Directory and byte-limited request pages passed in text and JSON at 375px");
  await page.setViewportSize({ width: 1360, height: 1024 });
  console.log("Retained case page, stale click, history recall and explicit refresh passed");
  const capacity = async (n: number) => {
    const count = await terminal.locator(".ran").count();
    await terminal.locator('.term-starts [data-run="ops capacity show --site S-10"]').click();
    const reply = terminal.locator(".ran").nth(count);
    await reply.locator(".term-meta").waitFor();
    assert.match(await reply.locator("pre").innerText(), new RegExp(`refrigerated +${n} `));
  };
  await capacity(2);
  const storedDigest = async () => {
    const digest = await shift.locator(".verdict.yes code").getAttribute("title");
    assert(digest && /^[0-9a-f]{64}$/.test(digest));
    return digest;
  };
  const heads = async () => {
    await prompt.fill("ledger head");
    return (await readReply(terminal.locator("form button"), 0)).locator("pre").innerText();
  };
  const revisit = async (id: string, number: number, when: string, digest: string) => {
    const before = await accepted();
    const anchor = await heads();
    const fresh = await readReply(terminal.locator('.term-starts [data-run="next"]'), 4);
    const pageLink = fresh.getByRole("button", { name: "fdcare case show C-1-1003", exact: true }).first();
    const button = shift.locator(`[data-move="${id}"][data-receipt]`);
    assert.equal(await button.innerText(), `View 1004’s entry #${number}`);
    await button.press("Enter");
    const receipt = shift.locator(".verdict.receipt");
    await receipt.waitFor();
    assert(await button.evaluate((el) => el === document.activeElement));
    await button.click();
    assert.equal(await receipt.locator(".micro").textContent(), `Shift history, entry ${number}`);
    assert((await receipt.innerText()).includes(when));
    assert.equal(await receipt.locator("code").getAttribute("title"), digest);
    assert((await shift.locator("[data-link-out]").innerText()).includes(`#${number} ${digest.slice(0, 8)}`));
    assert.deepEqual(await accepted(), before);
    await bays(3);
    assert.equal(await heads(), anchor);
    await checkHolds(await readReply(pageLink, 0));
  };
  await move("cool-1004", "1004 is in the cooler.");
  const morning = await storedDigest();
  await bays(3);
  await move("countersign-1005", "Custody moves in Sim.");
  await move("release-1001", "Refusal 120");
  await revisit("cool-1004", 38, "6:00 am", morning);
  await capacity(3);
  const day = await activate("day");
  const schedule = await day.locator("[data-out]").textContent();
  const lab = await activate("lab");
  // Each ranking belongs to just one radius. Check the same turn as the
  // slider edits so even a fast worker cannot conceal old, clickable totals.
  await page.setViewportSize({ width: 375, height: 950 });
  await lab.locator("[data-seg=mode] [data-v=circle]").click();
  const choices = lab.locator("[data-list=circle]");
  const leader = choices.locator("button").first();
  await leader.waitFor();
  assert.equal(await leader.locator("span").textContent(), "New York County, NY");
  assert.equal(await leader.locator("b").textContent(), "16.6M");
  const during = await lab.evaluate((el) => {
    const list = el.querySelector("[data-list=circle]")!;
    const input = el.querySelector<HTMLInputElement>("[data-range=miles] input")!;
    const height = list.getBoundingClientRect().height;
    const edits = ["150", "5"].map((value) => {
      input.value = value;
      input.dispatchEvent(new Event("input", { bubbles: true }));
      const count = list.childElementCount;
      el.querySelector("canvas")!.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft" }));
      return [count, list.childElementCount, list.getAttribute("aria-busy"), list.getBoundingClientRect().height];
    });
    return { height, edits };
  });
  assert(during.height > 0);
  assert.deepEqual(during.edits, [[0, 0, "true", during.height], [0, 0, "true", during.height]]);
  await leader.waitFor();
  assert.equal(await choices.getAttribute("aria-busy"), null);
  assert.equal(await choices.evaluate((el) => el.getBoundingClientRect().height), during.height);
  assert.equal(await choices.locator("button").count(), 6);
  assert.match(await lab.locator("[data-tried=circle]").innerText(), /3,144 tried in/);
  assert.equal(await leader.locator("span").textContent(), "Washoe County, NV");
  assert.equal(await leader.locator("b").textContent(), "457K");
  await leader.click();
  await lab.locator('.lab-big b[aria-label="457,319"]').waitFor();
  assert.match(await lab.locator("[data-when]").innerText(), /within 5 miles/);
  assert.equal(await leader.getAttribute("aria-pressed"), "true");
  await lab.locator("[data-seg=mode] [data-v=county]").click();
  const closure = lab.getByRole("combobox", { name: "County to close" });
  assert.equal(await closure.inputValue(), "Harris County, TX");
  await closure.fill("Washington County, CO");
  const colorado = lab.getByRole("option", { name: "Washington County, CO", exact: true });
  assert.equal(await colorado.getAttribute("aria-selected"), "true");
  assert.equal(await closure.getAttribute("aria-activedescendant"), await colorado.getAttribute("id"));
  await closure.press("Enter");
  await lab.locator('.lab-big b[aria-label="2,735"]').waitFor();
  assert.equal(await lab.locator("[data-when] b").textContent(), "Washington County, CO");
  assert.equal(await lab.locator('[data-list=county] [aria-pressed=true]').count(), 0);
  await lab.locator("[data-list=county] button").first().click();
  await lab.locator('.lab-big b[aria-label="7,419,855"]').waitFor();
  assert.equal(await closure.inputValue(), "Los Angeles County, CA");
  await page.setViewportSize({ width: 1360, height: 1024 });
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
  assert.equal(await shift.locator("[data-receipt]").count(), 0);
  await bays(3);
  assert.equal(await lab.locator("[data-scrub]").inputValue(), "21");
  await check("replay", true);
  assert.equal(await audit.locator(".digest").textContent(), await page.locator("[data-proof]").getAttribute("data-proof"));
  await audit.locator("[data-at]").first().click();
  await audit.locator("[data-check=mend]:enabled").waitFor();
  assert.equal(await audit.locator(".finding.idle").count(), 1);
  await check("verify", false);
  // The refusal's --cell C is a template. A damaged custody record must
  // not make the separate case ledger fail its own scoped check.
  await page.setViewportSize({ width: 375, height: 950 });
  const explanation = await readReply(terminal.locator('.term-starts [data-run="why 235"]'), 0);
  assert.match(await explanation.locator("pre").innerText(), /fdcare ledger verify --cell C\b/);
  assert.equal(await explanation.locator('[data-run="ledger verify"]').count(), 0);
  const custodyCell = explanation.getByRole("button", { name: "Check custody (CELL-CUST)", exact: true });
  const caseCell = explanation.getByRole("button", { name: "Check cases (CELL-CASE)", exact: true });
  assert.equal(await custodyCell.getAttribute("data-run"), "ledger verify --cell CELL-CUST");
  assert.equal(await caseCell.getAttribute("data-run"), "ledger verify --cell CELL-CASE");
  await caseCell.scrollIntoViewIfNeeded();
  await touchTarget(custodyCell);
  await touchTarget(caseCell);
  await snap("ledger-cells-mobile", terminal, 375);
  const onlyCases = await readReply(caseCell, 0);
  assert.match(await onlyCases.locator("pre").innerText(), /^CELL-CASE\s+verified/);
  assert.doesNotMatch(await onlyCases.locator("pre").innerText(), /CELL-CUST/);
  const damagedCustody = await readReply(custodyCell, 8);
  assert.match(await damagedCustody.locator("pre").innerText(), /FDCARE-REF-235/);
  assert.equal(await audit.locator(".finding.no").count(), 1);
  await audit.locator("[data-check=mend]").click();
  await audit.locator(".finding.idle").waitFor();
  await check("verify", true);
  const repaired = await readReply(custodyCell, 0);
  assert.match(await repaired.locator("pre").innerText(), /^CELL-CUST\s+verified/);
  assert.doesNotMatch(await repaired.locator("pre").innerText(), /CELL-CASE/);
  await page.setViewportSize({ width: 1320, height: 900 });
  await page.locator("[data-find]").first().click();
  await page.locator(".finder input").fill("Two stops");
  const hit = page.locator('.finder a[href="#journey"]').first();
  await hit.waitFor();
  assert.match(await hit.innerText(), /Precomputed study/);
  await page.keyboard.press("Escape");

  // Open a practice example from a cold chapter. Picking it must not
  // fetch the CLI, run a command or replace a line the reader is editing.
  const cliPath = await page.getAttribute('meta[name="wasm-fdcare"]', "content");
  assert(cliPath?.startsWith("/assets/fdcare-"));
  const cliUrl = base + cliPath;
  {
    await page.setViewportSize({ width: 375, height: 810 });
    const before = denied;
    blockedCompany = cliUrl;
    await page.goto(base + "/agents/#commands", { waitUntil: "domcontentloaded" });
    const directory = page.locator("#fig-verbs[data-ready]");
    const draft = directory.getByRole("button", { name: "Open in terminal" });
    await draft.press("Enter");
    await terminal.locator("form input:enabled").waitFor();
    assert.equal(await prompt.evaluate((input) => input === document.activeElement), true);
    assert.match(await prompt.inputValue(), /^clock explain US-TX-WAITING-2026-SYNTH --from /);
    await prompt.fill("why 340");
    await directory.locator('[data-pick="case show"]').click();
    await draft.click();
    assert.equal(await prompt.inputValue(), "why 340");
    assert.equal(await terminal.locator("[data-draft-notice]").isVisible(), true);
    await prompt.fill("");
    await draft.click();
    assert.equal(await prompt.inputValue(), "case show C-1-1003");
    assert.equal(await replies.count(), 1);
    assert.equal(denied, before);
    blockedCompany = "";
    const download = Promise.withResolvers<void>();
    held = { url: cliUrl, until: download.promise };
    try {
      await Promise.all([
        page.context().waitForEvent("request", (r) => r.url() === cliUrl),
        submit.click(),
      ]);
      assert.equal(await submit.isDisabled(), true);
      assert.equal(await replies.count(), 2);
    } finally {
      held = undefined;
      download.resolve();
    }
    await replies.nth(1).locator(".term-meta").waitFor();
    await checkHolds(replies.nth(1));
    await prompt.fill("why 235");
    await prompt.press("ArrowUp");
    assert.equal(await prompt.inputValue(), "case show C-1-1003");
    await prompt.press("ArrowDown");
    assert.equal(await prompt.inputValue(), "why 235");
    await page.setViewportSize({ width: 1320, height: 900 });
    await page.locator("[data-find]").first().click();
    await page.locator(".finder input").fill("cert show");
    await page.locator('.finder a[data-figure="verbs"][data-id="cert show"]').click();
    assert.equal(await prompt.inputValue(), "why 235");
    await prompt.fill("");
    await draft.click();
    assert.equal(await prompt.inputValue(), "cert show $CERT");
    await prompt.fill("replay $CERT");
    const replayed = await readReply(submit, 0);
    assert.match(await replayed.locator("pre").innerText(), /^match /);
    assert.equal(await replies.count(), 3);
    console.log("Practice examples stayed drafts until Run, with the reader’s history and certificate");
  }

  // Two refusals change neither the ledger nor the certificate. They
  // must still be visible, in order, and replayed by the company writer.
  {
    const review = shift.locator(".attempts");
    const rerun = review.getByRole("button", { name: "Replay my attempts" });
    const result = review.getByRole("status");
    const responses = () => review.locator("li strong").allTextContents();
    const count = denied;
    blockedCompany = cliUrl;
    try {
      await page.setViewportSize({ width: 375, height: 950 });
      await page.goto(base + "/company/?load=choices#shift", { waitUntil: "domcontentloaded" });
      await page.keyboard.press("Escape");
      await activate("shift");
      await shift.locator(".verdict.idle").waitFor();
      assert.equal(await review.count(), 0);
      await move("release-1003", "Refusal 129");
      await review.locator("summary").press("Enter");
      await rerun.waitFor();
      await move("late-1004", "Refusal 122");
      assert.deepEqual(await responses(), ["Refused 129", "Refused 122"]);
      assert.deepEqual(await accepted(), beforeRefusal);
      assert.equal(denied, count, "Reviewing the list must not fetch the CLI");
      await rerun.press("Enter");
      await result.filter({ hasText: "Couldn’t replay" }).waitFor();
      assert(denied > count);
      assert(await rerun.evaluate((el) => el === document.activeElement));
    } finally {
      blockedCompany = "";
    }
    await activate("audit");
    const download = Promise.withResolvers<void>();
    held = { url: cliUrl, until: download.promise };
    // A byte change is queued behind this replay. Never announce an
    // earlier match, even between the two replies from the worker.
    const observed = await result.evaluateHandle((el) => {
      let matched = false;
      const observer = new MutationObserver((events) => {
        for (const e of events) for (const node of e.addedNodes) {
          if (node.textContent?.includes("Every attempt matched")) matched = true;
        }
      });
      observer.observe(el, { childList: true });
      return () => { observer.disconnect(); return matched; };
    });
    try {
      await Promise.all([
        page.context().waitForEvent("request", (r) => r.url() === cliUrl),
        rerun.press("Enter"),
      ]);
      assert(await rerun.isDisabled());
      await result.filter({ hasText: "Replaying" }).waitFor();
      await audit.locator("[data-at]:enabled").first().click();
      assert.equal(await result.textContent(), "");
    } finally {
      held = undefined;
      download.resolve();
    }
    await audit.locator("[data-check=mend]:enabled").waitFor();
    assert.equal(await observed.evaluate((seen) => seen()), false);
    await observed.dispose();
    await rerun.click();
    await result.filter({ hasText: "undo any byte edits" }).waitFor();
    await audit.locator("[data-check=mend]").click();
    await audit.locator(".finding.idle").waitFor();
    await rerun.press("Enter");
    await result.filter({ hasText: "0 recorded, 2 refused. All 72 records agree" }).waitFor();
    assert(await rerun.evaluate((el) => el === document.activeElement && el.getBoundingClientRect().height >= 44));
    await move("release-1001", "1001 leaves in Sim.");
    assert.equal(await result.textContent(), "");
    await move("cool-1004", "1004 is in the cooler.");
    await move("late-1004", "1004 can wait now.");
    await move("countersign-1005", "Custody moves in Sim.");
    await activate("terminal");
    const cut = await heads();
    const entries = await accepted();
    assert.equal(entries.length, 40);
    assert.deepEqual(await responses(), ["Refused 129", "Refused 122", "Recorded #37", "Recorded #38", "Recorded #39", "Recorded #40"]);
    assert.match(await review.innerText(), /certificate covers only the original night/);
    await rerun.click();
    const matched = "Every attempt matched. 4 recorded, 2 refused. All 80 records agree, including the operation journal.";
    await result.filter({ hasText: matched }).waitFor();
    await shift.locator("[data-receipt]").press("Enter");
    assert.equal(await result.innerText(), matched);
    assert.equal((await responses()).length, 6);
    assert.deepEqual(await accepted(), entries);
    assert.equal(await heads(), cut);
    await snap("review-shift-mobile", review, 375);
    await check("replay", true);
    assert.match(await audit.locator(".finding.yes").innerText(), /original 72 scripted records/);
    await shift.locator("[data-restart]").click();
    await shift.locator(".verdict.idle").waitFor();
    assert.equal(await review.count(), 0);
    assert.deepEqual(await accepted(), beforeRefusal);
    await page.setViewportSize({ width: 1320, height: 900 });
    console.log("Choices replayed on a separate disk and stayed separate from the certificate and shift history");
  }

  // Fail only the practice company's download. The preview must stay readable
  // and inert until a real retry repopulates both views from one worker.
  const companyPath = await page.getAttribute('meta[name="wasm-company"]', "content");
  assert(companyPath?.startsWith("/assets/company-"));
  blockedCompany = base + companyPath;
  try {
    // A hash-only navigation would retain the already running company.
    await page.goto(base + "/company/?load=retry#shift", { waitUntil: "domcontentloaded" });
    await page.evaluate(() => document.fonts.ready);
    await page.keyboard.press("Escape");
    await activate("shift");
    await activate("audit");
    await shift.locator(".shift-out").filter({ hasText: "ledger is unavailable" }).waitFor({ state: "attached" });
    await audit.locator(".finding.no").filter({ hasText: "preview bytes" }).waitFor({ state: "attached" });
    assert(denied > 0);
    console.log("Practice company requests blocked", denied);
    assert.equal(await shift.locator("[data-move]:disabled").count(), 11);
    assert.equal(await shift.locator("[data-deadlines]:disabled").count(), 1);
    assert.equal(await shift.locator("[data-rerun]").count(), 0);
    assert.equal(await audit.locator("[data-at]:disabled").count(), 128);
    assert.equal(await audit.locator("[data-check]:disabled").count(), 3);
    assert.equal(await shift.locator("[data-restart]:enabled").count(), 1);
    await shift.locator("[data-restart]").click();
    await shift.locator(".shift-out").filter({ hasText: "Restart failed" }).waitFor();
    assert.equal(await shift.locator("[data-move]:disabled").count(), 11);
    assert.equal(await audit.locator("[data-at]:disabled").count(), 128);
    // A link in the printed preview can outlive a failed company download.
    // No CLI ran, so show the failure without an exit code or a live cursor.
    await activate("terminal");
    const attempts = denied;
    const before = await replies.count();
    await listed.click();
    const failed = replies.nth(before);
    await failed.locator("pre").waitFor();
    assert(denied > attempts);
    assert.equal(await replies.count(), before + 1);
    assert.match(await failed.locator("pre").innerText(), /failed to fetch/i);
    assert.doesNotMatch(await failed.innerText(), /cu1:/);
    assert.equal(await failed.locator(".term-wait, .term-meta, button").count(), 0);
    assert.equal(await shift.locator("[data-move]:disabled").count(), 11);
  } finally {
    blockedCompany = "";
  }
  await shift.locator("[data-restart]").click();
  await shift.locator(".verdict.idle").waitFor();
  await bays(3);
  // The CLI loads on the first check. Change a byte while that check is
  // in flight. Even a transient green result for the old bytes is wrong.
  const deadlines = shift.locator("[data-deadlines]");
  const times = shift.locator("#shift-times");
  const clockRows = async (expected: string[][]) => {
    await times.locator("li").first().waitFor();
    assert.deepEqual(await times.locator("li").evaluateAll((rows) => rows.map((row) =>
      [row.querySelector("span")?.textContent, row.querySelector("strong")?.textContent])), expected);
    assert.equal(await times.locator("li.past").count(), expected.filter(([, left]) => left?.endsWith("overdue")).length);
    assert.equal(await times.evaluate((box) => box.scrollWidth === box.clientWidth), true);
  };
  const initialClocks = [
    ["1005 Countersignature", "15 min left"],
    ["1004 Holding estimate", "19 h 5 min left"],
    ["1005 Holding estimate", "23 h 20 min left"],
  ];
  const missed = [
    ["1005 Countersignature", "24 h 45 min overdue"],
    ["1005 Holding estimate", "1 h 40 min overdue"],
  ];
  // No CLI is needed to start the shift. A failed on-demand read can
  // be retried and must not create a move or show the preview as live.
  const beforeClocks = await accepted();
  blockedCompany = cliUrl;
  try {
    const before = denied;
    await deadlines.click();
    await times.filter({ hasText: "command line didn’t load" }).waitFor();
    assert(denied > before);
    assert.equal(await times.locator("li").count(), 0);
    await deadlines.click();
    assert.equal(await deadlines.getAttribute("aria-expanded"), "false");
    assert.deepEqual(await accepted(), beforeClocks);
  } finally {
    blockedCompany = "";
  }
  const cli = Promise.withResolvers<void>();
  held = { url: cliUrl, until: cli.promise };
  const out = audit.locator("[data-out]");
  const watcher = await out.evaluateHandle((el) => {
    let clean = false;
    let oldClocks = false;
    const observer = new MutationObserver((events) => {
      for (const e of events) for (const added of e.addedNodes) {
        if (added instanceof Element && added.matches(".finding.yes")) clean = true;
        if (added instanceof Element && added.matches("ul")) oldClocks = true;
      }
    });
    observer.observe(el, { childList: true });
    observer.observe(document.getElementById("shift-times")!, { childList: true });
    return () => { observer.disconnect(); return { clean, oldClocks }; };
  });
  try {
    await Promise.all([
      page.context().waitForEvent("request", (r) => r.url() === cliUrl),
      audit.locator("[data-check=verify]").click(),
    ]);
    // Both reads precede the edit in the worker. The old board must
    // never flash on screen, even for a single message before the flip.
    await deadlines.click();
    await times.filter({ hasText: "Reading deadlines" }).waitFor();
    await audit.locator("[data-at]").first().click();
    await out.filter({ hasText: "Reading the custody ledger" }).waitFor();
  } finally {
    held = undefined;
    cli.resolve();
  }
  await audit.locator("[data-check=mend]:enabled").waitFor();
  await times.filter({ hasText: "Deadlines unavailable" }).waitFor();
  assert.deepEqual(await watcher.evaluate((seen) => seen()), { clean: false, oldClocks: false });
  await watcher.dispose();
  await deadlines.click();
  await check("verify", false);
  assert.equal(await audit.locator(".v-head").innerText(), "Caught.");
  await audit.locator("[data-check=mend]").click();
  await check("verify", true);
  const auditCount = async () => (await audit.locator(".cells li b").allTextContents())
    .reduce((sum, count) => sum + Number(count), 0);
  assert.equal(await auditCount(), 72);
  assert.equal(await listed.getAttribute("data-run"), command);
  const retried = await readReply(listed, 0);
  await checkHolds(retried);
  console.log("Printed case link recovered after company download failure");
  const originalLink = await shift.locator("[data-link-out]").innerText();
  const shiftClock = shift.locator(".shift-at");
  await deadlines.click();
  await clockRows(initialClocks);
  assert.deepEqual(await accepted(), beforeClocks);
  const custodyBoard = async () => {
    await prompt.fill("case board");
    return (await readReply(terminal.locator("form button"), 0)).locator("pre").innerText();
  };
  const handoff = async () => {
    const list = await readReply(terminal.locator('.term-starts [data-run="next"]'), 4);
    return list.getByRole("button", { name: "fdcare case show C-1-1005", exact: true }).first();
  };
  await move("late-1004", "Refusal 122");
  await clockRows(initialClocks);
  assert.equal(await shiftClock.locator("b").innerText(), "6:00 am");
  assert.match(await custodyBoard(), /2026-12-02T12:00:00Z[\s\S]*CustodyCountersignature .*\(Known\)/);
  await move("cool-1004", "Refusal 123");
  await move("release-1001", "1001 leaves in Sim.");
  await bays(2);
  await check("verify", true);
  assert.equal(await auditCount(), 74);
  const releasedHeads = await heads();
  await move("cool-1004", "1004 is in the cooler.");
  await clockRows([initialClocks[0]!, initialClocks[2]!]);
  assert.equal(await storedDigest(), morning);
  await check("verify", true);
  assert.equal(await auditCount(), 76);
  await revisit("cool-1004", 38, "6:00 am", morning);
  const initialHandoff = await handoff();
  await move("late-1004", "1004 can wait now.");
  await clockRows(missed);
  const tomorrow = await storedDigest();
  assert.notEqual(tomorrow, morning);
  assert.equal(await shiftClock.locator("b").innerText(), "7:00 am");
  assert.match(await shiftClock.innerText(), /Next day/);
  const outside = shift.locator(".ward.warm .soul").filter({ hasText: "1005" });
  assert.match(await outside.innerText(), /One signature of two.*25 h 40 min/);
  assert.match(await custodyBoard(), /2026-12-03T13:00:00Z[\s\S]*CustodyCountersignature .*\(Breached, past due\)/);
  const staleHandoff = await readReply(initialHandoff, 2);
  assert.match(await staleHandoff.locator("pre").innerText(), /FDCARE-REF-346.*stale custody cursor/s);
  const lateHandoff = await handoff();
  const pending = await readReply(lateHandoff, 0);
  assert.match(await pending.locator("pre").innerText(), /countersign by 2026-12-02T12:15:00Z \(Breached\)/);
  assert.match(await pending.locator("pre").innerText(), /holder removal-tech/);
  await move("release-1005", "Refusal 126");
  assert.match(await shift.locator(".verdict").innerText(), /driver remains responsible/);
  await move("cool-1004", "1004 already has a later record.");
  assert.match(await shift.locator(".verdict").innerText(), /Refusal 120/i);
  assert.match(await shift.locator("[data-link-out]").innerText(), /1004 is still in bay 1 the next morning/);
  await bays(3);
  await check("verify", true);
  assert.equal(await auditCount(), 78);
  await page.setViewportSize({ width: 375, height: 950 });
  await revisit("late-1004", 39, "7:00 am the next day", tomorrow);
  await clockRows(missed);
  assert(await deadlines.evaluate((b) => b.getBoundingClientRect().height >= 44));
  assert(await outside.evaluate((card) => {
    const row = card.parentElement;
    return row && card.clientWidth >= row.clientWidth - 2 && card.scrollWidth === card.clientWidth;
  }), "A single receiving card must have room for the elapsed time on a phone");
  assert.equal(await outside.locator(".elapsed").evaluate((label) => label.getClientRects().length), 1);
  await snap("saved-placement-mobile", shift, 375);
  // Reading history cannot make a damaged ledger look verified.
  await audit.locator("[data-at]").first().click();
  await audit.locator("[data-check=mend]:enabled").waitFor();
  await times.filter({ hasText: "Deadlines unavailable" }).waitFor();
  assert.equal(await times.locator("li").count(), 0);
  await check("verify", false);
  await shift.locator("[data-receipt]").click();
  assert.equal(await shift.locator(".verdict.receipt code").getAttribute("title"), tomorrow);
  assert.equal(await audit.locator(".finding.no .v-head").innerText(), "Caught.");
  await audit.locator("[data-check=mend]").click();
  await audit.locator(".finding.idle").waitFor();
  await clockRows(missed);
  await check("verify", true);
  assert.equal(await auditCount(), 78);
  await move("countersign-1005", "Custody moves in Sim.");
  await clockRows(missed.slice(1));
  assert.equal(await shiftClock.locator("b").innerText(), "7:00 am");
  assert.match(await shift.locator(".verdict").innerText(), /6 am on Dec 2 the night attendant/);
  assert.match(await outside.innerText(), /Out of the cooler 25 h 40 min/);
  assert.match(await custodyBoard(), /2026-12-03T13:00:00Z[\s\S]*HoldingClock .*\(Estimated, past due\)/);
  await check("verify", true);
  assert.equal(await auditCount(), 80);
  await check("replay", true);
  assert.match(await audit.locator(".finding.yes").innerText(), /original 72 scripted records/);
  assert.equal(await audit.locator(".digest").textContent(), await page.locator("[data-proof]").getAttribute("data-proof"));
  await shift.locator("[data-restart]").click();
  await shift.locator(".verdict.idle").waitFor();
  assert.equal(await shiftClock.locator("b").innerText(), "6:00 am");
  assert.equal(await deadlines.getAttribute("aria-expanded"), "false");
  assert.equal(await times.textContent(), "");
  await deadlines.click();
  await clockRows(initialClocks);
  assert.match(await custodyBoard(), /2026-12-02T12:00:00Z[\s\S]*CustodyCountersignature .*\(Known\)/);
  await check("verify", true);
  assert.equal(await auditCount(), 72);
  console.log("The shift and terminal agree at the next-day cut, after the scripted signature and on restart");
  await move("countersign-1005", "Custody moves in Sim.");
  await clockRows(initialClocks.slice(1));
  await bays(3);
  await check("verify", true);
  assert.equal(await auditCount(), 74);
  assert.notEqual(await heads(), releasedHeads, "Two different custody histories reported the same ledger heads");
  await shift.locator("[data-restart]").click();
  await shift.locator(".verdict.idle").waitFor();
  await check("verify", true);
  assert.equal(await auditCount(), 72);
  console.log("The release and countersignature each verified 74 records with different heads");
  await page.setViewportSize({ width: 1360, height: 1024 });
  console.log("Storage receipts preserved the entry, case page and custody and journal heads");
  console.log("Blocked practice views recovered on restart and verified the new custody and journal records");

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
    await pick("Washington County, CO", "4.48", "2", "3");
    await query.fill("Washington County, ZZ");
    assert.equal(await county.getByRole("option").count(), 0);
    await query.press("Escape");
    assert.equal(await query.inputValue(), "Washington County, CO");
    await query.fill("Washington");
    await query.press("ArrowDown");
    assert.equal(await query.getAttribute("aria-activedescendant"), await county.getByRole("option").nth(1).getAttribute("id"));
    await query.press("Tab");
    assert.equal(await query.inputValue(), "Washington County, CO");
    assert.equal(await query.getAttribute("aria-activedescendant"), null);
    assert.equal(await values.first().textContent(), "4.48");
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
  // The opener pins a chapter during layout. Use the section link to land
  // on this lazy-loaded figure even when a phone lays out the page slowly.
  await page.goto(base + "/money/#waiting", { waitUntil: "domcontentloaded" });
  await page.evaluate(() => document.fonts.ready);
  const wait = await activate("wait");
  const field = wait.locator('input[type="datetime-local"]');
  const result = wait.locator("[data-out]");
  const time = wait.locator("[data-took]");
  const reading = async (wall: string, binds: number) => {
    await time.filter({ hasText: /\d/ }).waitFor();
    assert.equal(await result.getAttribute("aria-busy"), null);
    assert.equal(await field.getAttribute("aria-invalid"), null);
    assert.equal(await result.locator(".read-track b").last().textContent(), wall);
    assert.equal(await result.locator(".read-row.binds").count(), binds);
  };
  const refused = async (reason: string) => {
    await result.locator(".wait-say").filter({ hasText: reason }).waitFor();
    assert.equal(await result.getAttribute("aria-busy"), null);
    assert.equal(await field.getAttribute("aria-invalid"), "true");
    assert.equal(await result.locator(".wait-chart, .from").count(), 0);
    assert.equal(await time.textContent(), "");
  };
  await reading("47 h", 1);
  assert(page.workers().some((w) => new URL(w.url()).pathname.startsWith("/assets/clock-")));
  await wait.locator("[data-v=autumn]").click();
  await reading("49 h", 1);
  await field.fill("2027-03-14T02:30");
  await refused("skipped hour");
  assert.match(await result.innerText(), /FDCARE-REF-109/);
  await field.fill("2027-03-12T02:30");
  await reading("47 h 30 min", 1);
  await snap("wait-mobile", wait, 375);
  assert(await wait.locator(".change span").evaluate((label) => {
    const sky = label.closest(".sky")?.getBoundingClientRect();
    const bounds = label.getBoundingClientRect();
    return sky && bounds.left >= sky.left && bounds.right <= sky.right;
  }), "The clock change label is clipped");
  await field.fill("");
  await refused("complete Central date");
  await field.fill("2061-01-01T00:00");
  await refused("2007 through 2060");
  // Queue two real requests in one JavaScript task. Even a transient first
  // answer after the later edit is stale, so observe the first completion.
  const first = await field.evaluate((el: HTMLInputElement) => {
    const out = el.closest("figure")?.querySelector("[data-out]");
    if (!out) throw Error("Missing clock result");
    return new Promise<string | null>((resolve, reject) => {
      const timer = setTimeout(() => reject(Error("No clock reply")), 30_000);
      const watch = new MutationObserver(() => {
        if (out.hasAttribute("aria-busy")) return;
        clearTimeout(timer);
        watch.disconnect();
        resolve(out.textContent);
      });
      watch.observe(out, { childList: true, attributes: true });
      for (const local of ["2027-06-08T22:00", "2027-11-07T01:30"]) {
        el.value = local;
        el.dispatchEvent(new Event("input", { bubbles: true }));
      }
    });
  });
  assert.match(first ?? "", /repeated hour/);
  await refused("FDCARE-REF-109");
  await snap("wait-refusal-mobile", wait, 375);
  await wait.locator("[data-v=plain]").click();
  await reading("48 h", 2);
  await snap("wait-desktop", wait, 1290);
  console.log("Clock worker, skipped and repeated hours, latest edit and recovery verified");

  // Hold the real module response while a reader changes the starting inputs.
  const enginePath = await page.getAttribute('meta[name="wasm-engine"]', "content");
  assert(enginePath?.startsWith("/assets/engine-"));
  const engineUrl = base + enginePath;
  const beforeLoad = async <T>(url: string, route: string, change: () => Promise<T>, deny = false) => {
    const download = Promise.withResolvers<void>();
    held = { url, until: download.promise, deny };
    try {
      await Promise.all([
        page.waitForRequest(url),
        page.goto(base + route, { waitUntil: "domcontentloaded" }).then((response) => {
          assert.equal(response?.status(), 200, `Expected a fresh document at ${route}`);
        }),
      ]);
      await page.evaluate(() => document.fonts.ready);
      return await change();
    } finally {
      held = undefined;
      download.resolve();
    }
  };
  const beforeEngine = <T>(route: string, change: () => Promise<T>) => beforeLoad(engineUrl, route, change);
  const chooseWhileLoading = async (fig: Locator, name: string, key: "Home" | "End") => {
    const field = fig.locator(`[data-range="${name}"] input:enabled`);
    await field.waitFor({ state: "visible" });
    await field.scrollIntoViewIfNeeded();
    await field.focus();
    assert(await field.evaluate((el) => el === document.activeElement));
    await field.press(key);
    assert.equal(await field.inputValue(), await field.getAttribute(key === "Home" ? "min" : "max"));
    assert.equal(await fig.locator("[data-out]").getAttribute("aria-busy"), "true");
  };
  const trade = page.locator('[data-fig="trade"]');
  const desk = page.locator('[data-fig="desk"]');
  const editCompany = async () => {
    await chooseWhileLoading(day, "cases", "Home");
    assert.equal(await day.locator(".gantt").count(), 0);
    await trade.scrollIntoViewIfNeeded();
    await trade.locator('[data-out][aria-busy="true"]').waitFor();
    assert.equal(await trade.locator("button:disabled").count(), 10);
    await chooseWhileLoading(desk, "calls", "Home");
    await desk.locator("[data-range=minutes] input").fill("17");
    await desk.locator("[data-range=patience] input").fill("5");
    assert.equal(await desk.locator(".desk").count(), 0);
  };
  const errorsBeforeCompany = issues.length;
  await beforeLoad(engineUrl, "/company/?load=offline#trade", editCompany, true);
  for (const fig of [trade, desk, day]) {
    await fig.locator(".failed").waitFor({ state: "attached" });
    assert.equal(await fig.locator("button:enabled,input:enabled").count(), 0);
    assert.equal(await fig.locator("[data-out]").getAttribute("aria-busy"), null);
  }
  assert.deepEqual(issues.slice(errorsBeforeCompany).map((message) => {
    const failure = /^Figure (\w+) did not start TypeError: Failed to fetch\b/.exec(message);
    assert(failure, message);
    return failure[1];
  }).sort(), ["day", "desk", "trade"]);
  issues.length = errorsBeforeCompany;
  const desktop = page.viewportSize()!;
  const timing = await beforeEngine("/company/#day", async () => {
    await editCompany();
    await page.setViewportSize({ width: 375, height: 950 });
    await day.scrollIntoViewIfNeeded();
    // A late scheduler can move everything below it, even a reader several
    // chapters away. Measure the very first layout with its timing visible.
    return day.locator(".fig-head").evaluateHandle((heading) => {
      const height = () => heading.getBoundingClientRect().height;
      const slot = heading.querySelector("[data-took]")!;
      const before = height();
      let first: number | undefined;
      const watch = new MutationObserver(() => {
        if (!slot.textContent) return;
        first = height();
        watch.disconnect();
      });
      watch.observe(slot, { childList: true });
      return () => [before, first, height()] as const;
    });
  });
  await activate("day");
  const [beforeTime, firstTime, afterTime] = await timing.evaluate((measure) => measure());
  await timing.dispose();
  assert(beforeTime > 0);
  assert.deepEqual([firstTime, afterTime], [beforeTime, beforeTime], "The scheduler heading moved on its first result");
  await page.setViewportSize(desktop);
  assert.equal(await day.locator(".lane.ready u").count(), 3);
  assert.equal(await day.locator(".lane .cold, .lane .hot").count(), 3);
  assert.equal(await day.locator("[data-out]").getAttribute("aria-busy"), null);
  await day.locator("[data-toggle=best]").click();
  assert.match(await day.locator(".gantt").getAttribute("aria-label") ?? "", /^First come, first served/);
  await activate("trade");
  assert.equal(await trade.locator("button:enabled").count(), 10);
  const pickCases = async (ids: string) => {
    for (const id of ids) await trade.locator(`[data-case="${id}"]`).click();
  };
  await pickCases("ABCD");
  await trade.locator("[data-solve]").click();
  assert.deepEqual(await trade.locator(".best b").allTextContents(), ["C", "E", "F", "G"]);
  assert.deepEqual(await trade.locator(".bars b").allTextContents(), ["$3,170", "$3,170", "$2,630"]);
  assert.match(await trade.locator(".trade-say").innerText(), /C, E, F and G.*\$540/);
  await pickCases("E");
  assert.equal(await trade.locator("[data-case=A]").getAttribute("aria-pressed"), "false");
  assert.equal(await trade.locator('[data-case][aria-pressed="true"]').count(), 4);
  await trade.locator("[data-clear]").click();
  assert.equal(await trade.locator('.best,[data-case][aria-pressed="true"]').count(), 0);
  await pickCases("CEFG");
  await trade.locator("[data-solve]").click();
  assert.match(await trade.locator(".trade-say").innerText(), /You matched the lowest cost/);
  await snap("trade-mobile", trade, 375);
  await activate("desk");
  const deskRows = desk.locator(".desk li");
  assert.equal(await deskRows.nth(1).locator(".lost-n b").textContent(), ">2%");
  assert.equal(await desk.locator(".desk .on p b").first().textContent(), "3");
  for (const [name, value] of [["calls", "6"], ["minutes", "14"], ["patience", "2"]] as const)
    await desk.locator(`[data-range=${name}] input`).fill(value);
  assert.deepEqual(await deskRows.evaluateAll((rows) => rows.map((r) => r.querySelectorAll(".lost").length)), [28, 13, 5, 1, 0]);
  assert.equal(await deskRows.last().locator(".lost-n b").textContent(), "0.7%");
  await snap("desk-mobile", desk, 375);
  await page.setViewportSize({ width: 1290, height: 950 });
  console.log("Read-only route preview, shared download failure, savings and queue thresholds verified");
  await beforeEngine("/atlas/#county", async () => {
    for (const name of ["share", "days", "sites"]) await chooseWhileLoading(county, name, "End");
    assert.equal(await plan.locator(".plan-from").count(), 0);
  });
  await activate("county");
  await plan.locator(".plan-from").filter({ hasText: "assigns 40%" }).waitFor();
  assert.equal(await plan.getAttribute("aria-busy"), null);
  assert.equal(await values.first().textContent(), "5,397.2");
  assert.equal(await values.last().textContent(), "248");
  assert.equal(await plan.locator(".pool .on b").textContent(), "2,732");
  console.log("Early schedule and county selections verified");

  const schedules = page.locator('[data-fig="schedules"]');
  const ambient = schedules.locator("[data-range=ambient] input");
  const swap = schedules.locator("[data-toggle=swap]");
  // A desktop-to-phone resize can bring the two practice panels above
  // custody into view. Let their previews finish opening the real ledger
  // before the crop, and prove these separate exercises left it intact.
  const verifyUnchangedPractice = async () => {
    await activate("shift");
    await shift.locator("[data-move=release-1001]:enabled").waitFor();
    await bays(3);
    assert.equal(await shift.locator("[data-link-out]").innerText(), originalLink);
    assert.equal(await shift.locator("[data-move].spent").count(), 0);
    await activate("audit");
    await check("verify", true);
    assert.equal(await auditCount(), 72);
  };
  await beforeEngine("/custody/?load=early#counts", async () => {
    await chooseWhileLoading(schedules, "ambient", "Home");
    await swap.click();
    assert.equal(await schedules.locator(".two-views").count(), 0);
  });
  await activate("schedules");
  assert.equal(await ambient.getAttribute("aria-valuetext"), "1 hour");
  assert.equal(await swap.getAttribute("aria-pressed"), "true");
  const intakes = schedules.locator(".counts tbody tr").first().locator("td");
  const codes = schedules.locator(".persons .call code");
  assert.deepEqual(await intakes.allTextContents(), ["2", "2", "0"]);
  assert.deepEqual(await codes.allTextContents(), ["121"]);
  assert.equal(await schedules.locator(".swapped").count(), 2);
  assert.match(await schedules.locator(".stay-track").nth(2).getAttribute("aria-label") ?? "", /at hour 35, unrefrigerated for 1 hour,/);
  await ambient.fill("12");
  assert.deepEqual(await intakes.allTextContents(), ["2", "2", "0"]);
  assert.match(await schedules.locator(".counts .call").innerText(), /original intake groups \(3, 1, 0\).*hour 24 on day 2/);
  await verifyUnchangedPractice();
  await activate("schedules");
  assert.equal(await ambient.inputValue(), "12");
  assert.deepEqual(await codes.allTextContents(), ["121"]);
  await snap("intake-boundary-mobile", schedules, 375);
  await ambient.fill("13");
  assert.deepEqual(await intakes.allTextContents(), ["3", "1", "0"]);
  await ambient.fill("25");
  assert.deepEqual(await codes.allTextContents(), ["122", "121"]);
  await swap.click();
  assert.deepEqual(await codes.allTextContents(), ["122"]);
  await ambient.fill("24");
  assert.equal(await schedules.locator(".persons .clean").count(), 1);
  assert.deepEqual(await intakes.allTextContents(), ["3", "1", "0"]);
  console.log("Intake day, swapped tags and the distinct holding limit verified");
  await page.setViewportSize({ width: 1290, height: 950 });
  await page.goto(base + "/custody/#cooler", { waitUntil: "domcontentloaded" });
  await page.evaluate(() => document.fonts.ready);
  const cooler = await activate("cooler");
  const display = cooler.locator("[data-range=temp] input");
  const hours = cooler.locator("[data-range=hours] input");
  const clock = cooler.locator(".clock-state");
  const interval = cooler.locator(".scale-read");
  const unit = (scale: string) => cooler.locator(`[data-seg=scale] [data-v=${scale}]`).click();
  assert.equal(await hours.getAttribute("aria-label"), "Hours since intake");
  await hours.fill("24");
  await unit("F");
  assert.equal(await display.getAttribute("aria-valuetext"), "≈ 39.9 °F");
  assert.match(await interval.textContent() ?? "", /4\.4 °C.*39\.83 °F.*40\.01 °F/);
  assert.equal(await clock.textContent(), "The clock keeps running");
  await display.fill("400");
  await display.fill("399");
  assert.equal(await display.getAttribute("aria-valuetext"), "39.9 °F");
  await unit("C");
  assert.equal(await display.getAttribute("aria-valuetext"), "≈ 4.4 °C");
  assert.match(await interval.textContent() ?? "", /39\.9 °F.*39\.85 °F.*39\.95 °F/);
  assert.equal(await clock.textContent(), "The clock stops");
  const band = () => cooler.locator(".band").evaluate((el) => getComputedStyle(el).backgroundColor);
  const cold = await band();
  await hours.fill("25");
  assert.equal(await clock.textContent(), "The limit has passed 122");
  assert.equal(await band(), cold);
  await display.fill("43");
  assert.equal(await cooler.locator(".cooler.breached .clock-state code").textContent(), "122");
  assert.match(await cooler.locator(".clock-state + p").textContent() ?? "", /ends exposure at hour 25/);
  await verifyUnchangedPractice();
  await activate("cooler");
  assert.equal(await clock.textContent(), "The limit has passed 122");
  await snap("late-first-reading", cooler, 375);
  await hours.fill("24");
  assert.equal(await clock.textContent(), "The clock stops");
  console.log("Original thermometer interval and late first refrigeration verified");

  const cast = page.locator('[data-fig="nowcast"]');
  const cutoff = cast.locator('[data-range="now"] input');
  const week = async (date: string, first: string, model: string, later: string) => {
    await cast.locator("caption").filter({ hasText: "Reporting cutoff " + date }).waitFor({ state: "attached" });
    assert.equal(await cutoff.getAttribute("aria-valuetext"), date);
    assert.equal(await cast.locator('[data-range="now"] output').textContent(), date);
    const label = await cast.locator(".cast-plot").getAttribute("aria-label");
    assert(label && label.startsWith(`Reporting week ending ${date}.`));
    assert(label.includes(`First report ${first}. Model ${model}. Later count ${later}.`));
    const cells = await cast.locator(".cast-table tbody tr:last-child td").allTextContents();
    assert.deepEqual(cells.slice(1), [first, model, later]);
    assert.equal(await cast.locator(".cast-out .got dd").textContent(), first);
    assert.equal(await cast.locator(".cast-out .est dd").textContent(), model);
  };
  await beforeEngine("/evidence/#nowcast", async () => {
    await cast.locator(".controls:not([inert])").waitFor();
    await week("Jan 24, 2026", "23,534", "59,939", "64,790");
    await cast.locator(".cast-table summary").click();
    await cutoff.press("Home");
    await cutoff.press("ArrowRight");
    await week("Jan 11, 2025", "No report", "Unavailable", "64,889");
    assert.equal(await cast.locator(".week .est").count(), 0);
    assert.match(await cast.locator(".score").innerText(), /Calculating/);
  });
  await activate("nowcast");
  await week("Jan 11, 2025", "No report", "Unavailable", "64,889");
  assert.equal(await cast.locator(".cast-table[open]").count(), 1);
  assert.match(await cast.locator(".score").innerText(), /60 matched weeks/);
  await cast.locator(".cast-table summary").click();
  await snap("nowcast-missing", cast, 375);
  await cutoff.press("End");
  await week("Sep 19, 2026", "23,578", "60,139", "Unsettled");
  await snap("nowcast-last", cast, 1290);
  console.log("Historical reports verified before and after the model loaded");

  const phrases = page.locator('[data-fig="phrases"]');
  const trust = page.locator('[data-fig="trust"]');
  const preneed = page.locator('[data-fig="preneed"]');
  const sentence = phrases.getByRole("textbox", { name: "Sample sentence for a local wording check" });
  const wording = phrases.locator("[data-out]");
  const editExamples = async () => {
    await phrases.locator("textarea:enabled").waitFor();
    await phrases.getByRole("button", { name: "The cooler" }).click();
    assert.match(await sentence.inputValue(), /38 °F/);
    await sentence.fill("Release the remains.");
    assert.equal(await wording.getAttribute("aria-busy"), "true");
    assert.equal(await wording.locator("mark,.swaps,.said,.call").count(), 0);
    // All three await the same engine. Exercise each control before either
    // releasing that download or failing it for all three figures.
    await trust.scrollIntoViewIfNeeded();
    for (const [key, end] of [
      ["casket", "Home"], ["casketCost", "End"], ["marker", "End"], ["markerCost", "Home"], ["contracts", "Home"],
    ] as const) await chooseWhileLoading(trust, key, end);
    assert.equal(await trust.locator(".fl").count(), 0);
    await preneed.scrollIntoViewIfNeeded();
    for (const key of ["price", "earnings"]) await chooseWhileLoading(preneed, key, "End");
    await preneed.locator("[data-v=full]").click();
    await preneed.locator("[data-v=seller]").click();
    assert.equal(await preneed.locator(".sankey,.flow-proof").count(), 0);
  };
  const errorsBeforeCheck = issues.length;
  // The preceding report is in the same chapter. A fragment change alone
  // would keep its loaded engine and never exercise a failed download.
  await beforeLoad(engineUrl, "/evidence/?load=offline#words", editExamples, true);
  for (const fig of [phrases, trust, preneed]) {
    await fig.locator(".failed").waitFor({ state: "attached" });
    assert.equal(await fig.locator("textarea:enabled,button:enabled,input:enabled").count(), 0);
    assert.equal(await fig.locator("[data-out]").getAttribute("aria-busy"), null);
    assert.equal(await fig.locator("[data-out]").textContent(), "");
  }
  assert.deepEqual(issues.slice(errorsBeforeCheck).map((message) => {
    const failure = /^Figure (\w+) did not start TypeError: Failed to fetch\b/.exec(message);
    assert(failure, message);
    return failure[1];
  }).sort(), ["phrases", "preneed", "trust"]);
  issues.length = errorsBeforeCheck;
  await beforeEngine("/evidence/?load=retry#words", editExamples);
  await activate("preneed");
  assert.equal(await preneed.locator("[data-v=full]").getAttribute("aria-pressed"), "true");
  assert.equal(await preneed.locator("[data-v=seller]").getAttribute("aria-pressed"), "true");
  assert.match(await preneed.locator(".sankey svg").getAttribute("aria-label") ?? "", /\$20,000 paid.*refund is \$23,000/);
  assert.equal(await preneed.locator(".flow-proof code").textContent(), "949ade4d0ca28925…8ff38d73");
  await activate("trust");
  assert.deepEqual(await trust.locator(".floor .on b").allTextContents(), ["$6,600", "$1,200"]);
  assert.deepEqual(await trust.locator(".fl-out dd").allTextContents(), ["$10,250", "$9,160"]);
  assert.equal(await trust.locator(".hole b").textContent(), "$10,900");
  await trust.locator("[data-range=markerCost] input").fill("3000");
  assert.deepEqual(await trust.locator(".fl-out dd").allTextContents(), ["$12,350", "$12,350"]);
  assert.equal(await trust.locator(".hole.none b").textContent(), "$0");
  await snap("trust-cost-mobile", trust, 375);
  await activate("phrases");
  assert.equal(await wording.locator(".said").textContent(), "Release the remains.");
  assert.match(await wording.innerText(), /This check cannot approve a message or authorize an action/);
  assert.equal(await wording.locator(".ok").count(), 0);
  await snap("words-local-mobile", phrases, 375);
  await sentence.fill("📝 <sample> Fully funded");
  assert.equal(await wording.locator("mark").textContent(), "Fully funded");
  assert.equal(await wording.locator("sample,.call").count(), 0);
  await phrases.getByRole("button", { name: "The release" }).click();
  assert.deepEqual(await wording.locator("mark").allTextContents(), ["Identity verified", "authorized for cremation"]);
  await sentence.fill("");
  assert.match(await wording.innerText(), /Type a sample sentence/);
  console.log("Wording check, independent costs and Texas cancellation verified across shared failure and recovery");

  // On a slow load the January 23 preview cannot answer for a different
  // day. Keep the worker and its real network, delaying only the response.
  const twinPath = await lab.getAttribute("data-twin");
  assert(twinPath?.startsWith("/data/twin."));
  const calendar = lab.locator("[data-scrub]");
  const waiting = async (d: number, date: string) => {
    assert.equal(await calendar.inputValue(), String(d));
    assert.equal(await calendar.getAttribute("aria-valuetext"), date);
    assert.equal(await lab.locator("[data-when] b").textContent(), date);
    assert.equal(await lab.locator(".lab").getAttribute("aria-busy"), "true");
    assert.equal(await lab.locator(".lab-big,.plan-proof").count(), 0);
    assert.equal(await lab.locator(".lab-plate").isVisible(), false);
    assert.equal(await lab.locator("[data-play]:enabled,[data-seg] button:enabled").count(), 0);
  };
  const network = (tag: string, edit: () => Promise<void>, deny = false) =>
    beforeLoad(base + twinPath, "/twin/?load=" + tag + "#lab", edit, deny);
  await network("study", async () => {
    await lab.locator("[data-compare]").click();
    await waiting(21, "Wednesday, January 22");
  });
  await activate("lab");
  assert.equal(await calendar.inputValue(), "21");
  assert.equal(await lab.locator(".lab-big b").getAttribute("aria-label"), "73,364,433");
  assert.match(await lab.locator(".plan-proof").innerText(), /8,134,704 residents/);
  assert.equal(await lab.locator(".lab").getAttribute("aria-busy"), null);
  await network("calendar", async () => {
    await lab.locator("[data-compare]").click();
    await calendar.fill("45");
    await waiting(45, "Saturday, February 15");
  });
  await activate("lab");
  assert.equal(await calendar.inputValue(), "45");
  assert.equal(await lab.locator(".lab-big b").getAttribute("aria-label"), "23,590,581");
  // The 2,234 closed cells in the weather control contain 2,408 listings.
  assert.match(await lab.locator(".lab-closed").innerText(), /2,408 of 19,726 listings closed/);
  assert.match(await lab.locator(".plan-proof").innerText(), /2,166,910 residents/);
  await network("restore", async () => {
    // Session history may restore a value without an input event.
    await calendar.evaluate((el) => { (el as HTMLInputElement).value = "54"; });
  });
  await activate("lab");
  assert.equal(await calendar.getAttribute("aria-valuetext"), "Monday, February 24");
  assert.equal(await lab.locator(".lab-big b").getAttribute("aria-label"), "439,844");
  assert.match(await lab.locator(".lab-closed").innerText(), /96 of 19,726 listings closed/);
  assert.match(await lab.locator(".plan-proof").innerText(), /188,295 residents/);
  // A correct final answer can hide a frame with today's date over yesterday's
  // counts. Observe every publication, including two edits in one browser task.
  const publications = await lab.evaluateHandle((el) => {
    const rows: (string | undefined | null)[][] = [];
    const watch = new MutationObserver(() => {
      rows.push([
        el.querySelector("[data-when] b")?.textContent,
        el.querySelector(".lab-big b")?.getAttribute("aria-label"),
        el.querySelector(".plan-proof")?.textContent?.match(/of ([\d,]+) residents/)?.[1],
      ]);
    });
    for (const box of el.querySelectorAll("[data-when], [data-out], [data-plan]")) watch.observe(box, { childList: true });
    return () => { watch.disconnect(); return rows; };
  });
  await calendar.fill("21");
  await lab.locator(".plan-proof").filter({ hasText: "8,134,704 residents" }).waitFor();
  await calendar.evaluate((el: HTMLInputElement) => {
    for (const day of ["54", "45"]) {
      el.value = day;
      el.dispatchEvent(new Event("input", { bubbles: true }));
    }
  });
  await lab.locator(".plan-proof").filter({ hasText: "2,166,910 residents" }).waitFor();
  assert.deepEqual(await publications.evaluate((finish) => finish()), [
    ["Wednesday, January 22", "73,364,433", "8,134,704"],
    ["Saturday, February 15", "23,590,581", "2,166,910"],
  ]);
  await publications.dispose();
  assert.equal(await lab.locator(".lab").getAttribute("aria-busy"), null);
  // Lose the live solver after a successful plan. The next selection must
  // never inherit the last proof. Account for the one planted exception.
  const solver = page.workers().find((w) => new URL(w.url()).pathname.startsWith("/assets/twin-"));
  assert(solver);
  const beforeFault = issues.length;
  const fault = "Planted winter solver error";
  const reported = page.waitForEvent("pageerror", (e) => e.message === fault);
  await solver.evaluate((message) => { setTimeout(() => { throw Error(message); }, 0); }, fault);
  await reported;
  assert.deepEqual(issues.splice(beforeFault), [fault]);
  // Sample at the DOM change itself. Even a very short CSS transition
  // can keep the obsolete map visible for another frame.
  const firstNotice = await lab.evaluateHandle((el) => {
    let visibility: string[] = [];
    const watch = new MutationObserver(() => {
      visibility = Array.from(el.querySelectorAll(".lab-plate, .lab-plate > *"), (node) => getComputedStyle(node).visibility);
      watch.disconnect();
    });
    watch.observe(el.querySelector("[data-out]")!, { childList: true });
    return () => visibility;
  });
  await calendar.fill("54");
  await lab.locator("[data-out]").filter({ hasText: "No result for this selection" }).waitFor();
  assert.deepEqual(await firstNotice.evaluate((read) => read()), ["hidden", "hidden", "hidden"]);
  await firstNotice.dispose();
  assert.equal(await lab.locator("input:enabled,button:enabled,.lab-big,.plan-proof,[aria-busy=true]").count(), 0);
  assert.equal(await lab.locator(".lab-plate").isVisible(), false);
  assert.equal(await lab.locator("[data-when]").textContent(), "Map unavailable");
  await page.reload({ waitUntil: "domcontentloaded" });
  await activate("lab");
  await lab.locator("[data-compare]").click();
  await lab.locator(".plan-proof").filter({ hasText: "8,134,704 residents" }).waitFor();
  assert.equal(await lab.locator(".lab-big b").getAttribute("aria-label"), "73,364,433");
  assert.equal(await lab.locator(".lab-plate").isVisible(), true);
  const previousErrors = issues.length;
  await network("offline", async () => {
    await calendar.fill("42");
    await waiting(42, "Wednesday, February 12");
  }, true);
  await lab.locator(".failed").waitFor({ state: "attached" });
  assert.equal(issues.length, previousErrors + 1);
  assert.match(issues.pop()!, /^Figure lab did not start\b/);
  assert.equal(await lab.locator("input:enabled,button:enabled").count(), 0);
  assert.equal(await lab.locator(".lab-big,.plan-proof").count(), 0);
  assert.match(await lab.locator("[data-out]").innerText(), /No result for this selection/);
  console.log("Winter comparison, live edits, calendar restoration, solver failure, reload and offline startup verified");

  await page.goto(base + "/", { waitUntil: "domcontentloaded" });
  await snap("home", page.locator(".hero-copy"), 1360);
  await snap("home-mobile", page.locator(".hero-copy"), 375);
  const night = await activate("night");
  const timeOfNight = night.getByRole("slider", { name: "Time of night" });
  for (const minute of [494, 495, 496, 495, 494]) {
    await timeOfNight.fill(String(minute));
    assert.equal(await timeOfNight.getAttribute("aria-valuetext"), `2:${minute - 480} am`);
    const tape = await night.locator("[data-tape]").textContent();
    assert.equal(tape?.includes("Release is on hold"), minute >= 495);
    assert.equal(tape?.includes("An identity review opens for 1003"), minute >= 496);
    assert.equal(await night.locator("[data-stats] dd").nth(1).textContent(), "3 of 3");
  }
  assert.deepEqual(issues, []);
} finally {
  try {
    await browser?.close();
  } finally {
    server.stop(true);
  }
}
