/**
 * Renders the share images: media/share/<id>.jpg (1200x630, Open Graph) and <id>-wide.jpg (1200x600, X)
 * for the overview and each chapter. Every card is a fresh photograph of the town or of a machine at work (src/stills.ts), the
 * county lights or the national twin, the chapter's headline, and one of its figures, answered by the same engine as the page.
 *
 *   bun run build && CHROME=/path/to/chrome bun src/share.ts [ids...]
 *
 * SHARE_OUT picks another folder while a card is being designed.
 */
import { existsSync, mkdirSync, readdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import type { Page } from "playwright-core";
import { actViews } from "./chapters/boundary";
import { cast, reports } from "./chapters/evidence";
import { actCount, refusalCount } from "./data";
import { comparisons, percent, request as castRequest, startReport, view as castView, type Answer as Cast } from "./figures/nowcast";
import { initial, request as preneedRequest, view as preneedView, type Answer as Refund } from "./figures/preneed";
import { chapters } from "./home";
import { ask, company as practice, night } from "./kernel";
import { escape, mark, origin } from "./layout";
import { stays as people } from "./model/custody";
import { moves } from "./model/shift";
import { outcome, recovery } from "./nation";
import { grouped, ICONS, title } from "./parts";
import { serve } from "./serve";
import { serifGaps } from "./serif";
import { currentSite } from "./distribution";
import { headline, scopeAt } from "./scope";
import { studio, working, type MachineShot, type Still } from "./stills";

const root = resolve(import.meta.dir, "..");
const site = currentSite(root);
const into = resolve(root, process.env.SHARE_OUT ?? "media/share");
const only = new Set(process.argv.slice(2));
if (!existsSync(join(site, "index.html"))) throw Error(`${site} has no build: run \`bun run build\` first.`);
mkdirSync(into, { recursive: true });

interface Card {
  /** The town, a machine, or the county lights or the national twin: left edge, top and width of the country. */
  shot: Omit<Still, "size"> | { machine: Omit<MachineShot, "size"> } | { lights: [number, number, number] } | { country: [number, number, number] };
  /** Widest the headline may be, and the size it starts from. */
  width: number;
  size: number;
  /** Below the headline. */
  body: string;
  /** Over the photograph. */
  over?: string;
}

/* ---------- The figures ---------- */
const stats = `<dl class="stats">${(
  [
    [String(actCount), "acts wait for a person"],
    [String(refusalCount), "refusals that explain themselves"],
    ["331M", "residents in a separate US tract model"],
  ] as const
)
  .map(([n, what]) => `<div><dt>${what}</dt><dd>${n}</dd></div>`)
  .join("")}</dl>`;

/** What the engine says to each move at six in the morning. */
const desk = practice();
const tried = ["swap-1001", "release-1002", "cool-1004", "resell-grave", "raid-care-fund", "release-1001"].map((id) => {
  const answer = desk.move(id);
  return `<p class="${answer.ok ? "ok" : ""}">${escape(moves.find((m) => m.id === id)!.name)}<b>${answer.ok ? `<svg viewBox="0 0 24 24">${ICONS.check}</svg>` : answer.code}</b></p>`;
});
const shift = `<div class="tried">${tried.join("")}</div>`;

const flame = `<svg viewBox="0 0 24 24">${ICONS.flame}</svg>`;
const acts = `<div class="flames">${[...actViews].sort((a, b) => Number(b.irreversible) - Number(a.irreversible)).map((a) => `<i class="${a.irreversible ? "irr" : ""}">${flame}</i>`).join("")}</div><p class="cap">${actViews.length} acts wait for a person. <b class="hot">${actViews.filter((a) => a.irreversible).length}</b> of them can’t be undone.</p>`;

const HOURS = 72;
const custody = `<div class="glass stays">${people(30, false)
  .map((s) => {
    const pct = (h: number) => `${(h / HOURS) * 100}%`;
    const warm = s.cold - s.intake;
    return `<p><b>Person ${s.unit}</b><span>${warm > 0 ? `<i class="hot" style="left:${pct(s.intake)};width:${pct(warm)}">${warm} h</i>` : ""}<i style="left:${pct(s.cold)};width:${pct(s.release - s.cold)}"></i></span></p>`;
  })
  .join("")}</div><p class="cap"><b class="no">30 hours</b> outside refrigeration. The daily totals never showed it.</p>`;

const cutoff = startReport(reports);
const evidence = `<div class="glass early">${cutoff ? castView(reports, cutoff, ask<Cast>(castRequest(reports, cutoff)), cast) : ""}<div class="miss">
<p>Mean absolute percentage error over ${cast.n} historical weeks</p>
${comparisons(cast).map(({ key, label, value }) => `<p class="${key}"><b>${percent(value)}</b>${label}</p>`).join("")}
<p>Lag chosen after comparison</p></div></div>`;

const money = `<div class="flow glass">${preneedView(initial, ask<Refund>(preneedRequest(initial))).split('<p class="flow-why">')[0]}</div><p class="cap">A $10,000 plan in installments, canceled in its first year.</p>`;

/** The top of the real list, from the command line's own output. */
desk.restart();
const list = [...desk.fdcare(["next"]).out.matchAll(/^\d+\. (fdcare case show \S+)[^(\n]*\(tier \d+: \w+\) ([^;]+);/gm)].slice(0, 3);
if (list.length < 3) throw Error("`fdcare next` no longer lists three cases");
const agents = `<div class="glass term"><p><i>$</i> fdcare next</p>${list.map(([, command, why], i) => `<p>${i + 1}. <b>${escape(command!)}</b> ${escape(why!)}</p>`).join("")}</div>`;

const inside = `<div class="glass seal"><code>${night.output.slice(0, 32)}<br>${night.output.slice(32)}</code><p>This build replayed ${night.records} records from one scripted Sim night. Compare its digest in the terminal.</p></div>`;

/** What the coldest day does, and what the plan gives back. */
const million = (n: number) => (n / 1e6).toFixed(1);
const storm = `<dl class="stats storm"><div class="out"><dt>modeled residents lose all listings within ten miles</dt><dd>${million(outcome.out)}M</dd></div><div class="back"><dt>maximum recovery at ${recovery.extra}% extra proximity capacity</dt><dd>${million(recovery.best)}M</dd></div><div><dt>using the nearest open cell only</dt><dd>${million(recovery.nearest)}M</dd></div></dl><p class="credit">January 23, 2025 scenario. Tract centers and rounded listings. 2020 Census, NOAA GHCN-Daily, Overture Maps.</p>`;

const pin = (x: number, y: number, tone: string, head: string, text: string) => `<div class="pin ${tone}" style="left:${x}px;top:${y}px"><b>${head}</b><span>${text}</span></div>`;

const cards: Record<string, Card> = {
  home: {
    shot: { look: "hero", shift: [0.1, 0.03], fov: 32 },
    width: 600,
    size: 68,
    body: stats,
    over: pin(1068, 256, "no", "Crematory", "1002 is on hold") + pin(826, 330, "no", "Cooler", "Full, 1 waiting outside") + pin(812, 176, "may", "Grave 214", "Sold once"),
  },
  twin: { shot: { country: [330, 40, 940] }, width: 560, size: 92, body: storm },
  company: { shot: { look: "company", shift: [0.24, -0.1] }, width: 620, size: 80, body: shift },
  boundary: { shot: { machine: { ...working.boundary!, shift: [0.21, -0.03], room: 1.24 } }, width: 640, size: 104, body: acts },
  custody: { shot: { machine: { ...working.custody!, shift: [0.2, 0.05], room: 1.32 } }, width: 560, size: 84, body: custody },
  evidence: { shot: { look: "street", shift: [0.04, -0.2], driven: 12.8 }, width: 700, size: 84, body: evidence },
  money: { shot: { machine: { ...working.money!, shift: [0.2, 0.2], room: 1.2 } }, width: 760, size: 64, body: money },
  atlas: { shot: { lights: [500, 122, 672] }, width: 430, size: 64, body: '<p class="cap long">Choose a US county to model winter cooler demand.</p><p class="credit">One light per US county, as bright as its deaths in the year to June 2025. US Census Bureau, Vintage 2025.</p>' },
  agents: { shot: { look: "office", shift: [0.2, -0.12] }, width: 660, size: 80, body: agents },
  inside: { shot: { look: "plan", shift: [0.12, -0.06] }, width: 640, size: 84, body: inside },
};

const jobs = [
  { id: "home", number: "", label: scopeAt("home"), headline },
  ...chapters.map((c) => ({ id: c.id, number: c.number, label: scopeAt(c.id), headline: c.title })),
].filter((j) => !only.size || only.has(j.id));
for (const j of jobs) if (!cards[j.id]) throw Error(`No card for ${j.id}`);
for (const j of jobs) for (const gap of serifGaps(title(j.headline))) throw Error(`${j.id} headline: ${gap}`);

/* ---------- The card ---------- */
const style = `
body{position:relative;width:1200px;height:100vh;overflow:hidden;background:#07090d;font-size:20px;line-height:1.4}
body::after{opacity:.05}
.shot,.shade{position:absolute;inset:0;width:100%;height:100%;object-fit:cover;max-width:none}
.shade{background:linear-gradient(90deg,rgb(7 9 13/.93) 0%,rgb(7 9 13/.72) 34%,transparent 64%),linear-gradient(0deg,rgb(7 9 13/.94) 0%,rgb(7 9 13/.6) 30%,transparent 56%),linear-gradient(180deg,rgb(7 9 13/.7),transparent 24%)}
.is-atlas .shade{background:none}
.is-twin .shade{background:linear-gradient(90deg,rgb(7 9 13/.95) 0%,rgb(7 9 13/.8) 34%,transparent 60%),linear-gradient(0deg,rgb(7 9 13/.96) 0%,rgb(7 9 13/.78) 24%,transparent 44%),linear-gradient(180deg,rgb(7 9 13/.7),transparent 22%)}
.storm dt{max-width:215px}.storm .out{border-color:rgb(255 72 92/.9)}.storm .out dd{color:#ff8b96}.storm .back{border-color:rgb(72 226 206/.9)}.storm .back dd{color:rgb(120 238 222)}
.is-home .shade{background:linear-gradient(90deg,rgb(7 9 13/.94) 0%,rgb(7 9 13/.78) 38%,transparent 66%),linear-gradient(0deg,rgb(7 9 13/.6),transparent 26%),linear-gradient(180deg,rgb(7 9 13/.7),transparent 24%)}
.edge{position:absolute;left:0;right:0;bottom:0;height:7px;background:linear-gradient(90deg,var(--twin),var(--company),var(--boundary),var(--custody),var(--evidence),var(--money),var(--atlas),var(--agents),var(--inside))}
.chapter .edge{background:linear-gradient(90deg,var(--c),color-mix(in srgb,var(--c) 30%,transparent))}
.card{position:absolute;inset:44px 56px 50px;display:flex;flex-direction:column}
.row{display:flex;align-items:center;justify-content:space-between}
.brand{gap:13px;font-size:28px}
.brand .mark{width:42px;height:42px}
.url{font:500 19px/1 var(--mono);color:#c3c8d3;letter-spacing:-.02em}
.say{margin-top:auto}
.joint{font-size:18px;gap:16px}
.joint>i{width:12px;height:12px;margin-left:5px}
h1{margin:20px 0 0;font-weight:800;line-height:.98;letter-spacing:-.05em;text-wrap:balance}
.say+div:not(:empty),.say+p{margin-top:26px}
.cap{margin-top:15px;color:#d5d9e2;font-size:21px;letter-spacing:-.015em}
.cap b{color:var(--c);font-weight:750}
.cap .no{color:var(--no)}.cap .hot{color:var(--flame)}
.cap.long{max-width:390px;text-wrap:balance;margin-top:22px;font-size:21px}
.credit{margin-top:auto;color:#969eae;font-size:14px}
.is-atlas .say{margin-top:92px}
.glass{border:1px solid rgb(196 210 240/.2);border-radius:20px;background:rgb(9 12 19/.8);padding:20px 24px}
.pin{left:0;top:0;padding:11px 18px 12px;border-radius:15px;font-size:19px;animation:none;background:rgb(9 12 19/.9);transform:translate(-50%,-100%)}
.pin::after{height:34px;width:2px}
.flames{display:flex;justify-content:space-between}
.flames i{width:24px;height:37px;color:var(--flame);opacity:.8}
.flames svg{width:100%;height:100%;fill:none;stroke:currentColor;stroke-width:1.5}
.flames .irr{opacity:1;filter:drop-shadow(0 0 9px rgb(247 185 85/.75))}
.flames .irr svg{fill:var(--flame)}
.stays{display:grid;gap:10px;width:640px;margin-bottom:0}
.stays p{display:grid;grid-template-columns:92px 1fr;align-items:center;font-size:17px;color:#c3c8d3}
.stays span{position:relative;height:25px;border-radius:8px;background:rgb(255 255 255/.05)}
.stays i{position:absolute;inset-block:0;display:grid;place-items:center;border-radius:8px;background:linear-gradient(90deg,#2fa99d,#56dccd);font-style:normal;font-weight:700;font-size:15px;color:#fff}
.stays .hot{background:repeating-linear-gradient(115deg,rgb(255 138 143/.75) 0 8px,rgb(255 138 143/.45) 8px 16px)}
.stays .warm{background:rgb(247 185 85/.4)}
.stats{display:flex;gap:34px;margin-top:30px}
.stats div{display:flex;flex-direction:column-reverse;justify-content:flex-end;padding-left:16px;border-left:2px solid rgb(247 185 85/.65)}
.stats dd{font-weight:780;font-size:38px;line-height:1.1;letter-spacing:-.045em}
.stats dt{max-width:150px;color:#d5d9e2;font-size:17px;line-height:1.3}
.is-home .say{margin-block:auto 0}
.tried{display:grid;grid-template-columns:repeat(3,1fr);gap:12px}
.tried p{display:flex;align-items:center;justify-content:space-between;gap:12px;min-height:64px;padding:8px 10px 8px 18px;border:1px solid rgb(255 138 143/.36);border-radius:15px;background:linear-gradient(90deg,rgb(20 13 18/.86),rgb(66 26 32/.86));color:#e6e3e6;font-size:19px;font-weight:560;line-height:1.22;letter-spacing:-.015em}
.tried b{display:grid;place-items:center;flex:none;width:66px;height:44px;border-radius:10px;background:rgb(255 138 143/.24);color:#ffc4c6;font:700 24px/1 var(--mono)}
.tried .ok{border-color:rgb(111 224 168/.55);background:linear-gradient(90deg,rgb(10 22 20/.88),rgb(24 72 52/.88));color:#fff}
.tried .ok b{background:rgb(111 224 168/.26);color:var(--ok)}
.tried svg{width:28px;height:28px;fill:none;stroke:currentColor;stroke-width:2.6;stroke-linecap:round;stroke-linejoin:round}
.early{display:grid;grid-template-columns:1fr 250px;gap:34px;align-items:center;padding:16px 28px 18px 14px}
.early .cast{display:block}
.early .cast-out,.early .cast-key,.early .cast-axis,.early .cast-guide,.early .cast-table{display:none}
.early .cast-plot{height:172px;margin-left:46px}
.early .cast-grid span{font-size:14px;top:-9px}
.early .cast-plot path{stroke-width:3}
.miss{display:grid;gap:9px}
.miss p{display:flex;align-items:baseline;gap:10px;color:#c3c8d3;font-size:16px;line-height:1.2}
.miss b{min-width:100px;color:#c7baff;font-size:28px;font-weight:800;line-height:1;letter-spacing:-.05em}
.miss .est b{color:#ffd48a}
.miss .carry b{color:#82e0cb}
.term{display:grid;gap:9px;background:rgb(5 7 11/.9);font:500 18.5px/1.4 var(--mono);letter-spacing:-.03em;color:#c3c8d3}
.term p{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.term p:first-child{color:#fff;font-weight:650}
.term i{color:var(--c);font-style:normal}
.term b{color:color-mix(in srgb,var(--c) 72%,#fff);font-weight:600}
.seal{display:grid;grid-template-columns:auto 1fr;gap:34px;align-items:center;background:rgb(9 12 19/.86)}
.seal code{color:color-mix(in srgb,var(--c) 75%,#fff);font:600 25px/1.5 var(--mono);letter-spacing:.02em}
.seal p{color:#d5d9e2;font-size:19px;line-height:1.4}
.flow{display:block;min-height:0;padding:34px 22px 14px 24px}
.flow .sankey{height:170px;padding-right:176px}
.flow .sankey .l,.flow .sankey .m{display:flex;align-items:baseline;gap:9px;transform:translateY(calc(-100% - 2px))}
.flow .sankey .m{left:calc((100% - 176px)*.46 + 26px);transform:translateY(9px)}.flow .sankey .m b{color:#fff}.flow .sankey .m span{color:#f4f1ea}.flow .sankey .r:not(.refund){transform:translateY(-24px)}.flow .sankey .r{left:calc(100% - 164px)}
.flow .sankey p span{font-size:17px}.flow .sankey p b{font-size:24px}.flow .sankey p.refund b{font-size:34px}
.flow .sankey .keep{fill:rgb(247 185 85/.62)}.flow .sankey .trust{fill:rgb(116 227 159/.58)}
`;
const homeCss = readdirSync(site).find((f) => /^home\.\w+\.css$/.test(f))!;
const html = (j: (typeof jobs)[number], card: Card, base: string, shot: string) => `<!doctype html><html lang="en"><head><meta charset="utf-8"><link rel="stylesheet" href="${base}/site.css"><link rel="stylesheet" href="${base}/${homeCss}"><style>${style}</style></head>
<body class="is-${j.id}${j.number ? ` chapter on-${j.id}` : ""}"><img class="shot" src="${shot}" alt=""><div class="shade"></div><div class="edge"></div>${card.over ?? ""}
<div class="card"><div class="row"><p class="brand">${mark}<span>Franken<b>Deathcare</b></span></p><p class="url">${new URL(origin).host}${j.number ? `/${j.id}` : ""}</p></div>
<div class="say"><p class="joint"><i></i>${j.number ? `<b>${j.number}</b>` : ""}${escape(j.label)}</p><h1 style="max-width:${card.width}px;font-size:${card.size}px">${title(j.headline)}</h1></div>${card.body}</div></body></html>`;

/** Lowers the headline's size until the card holds everything and no word is wider than its column. */
const fit = (page: Page) =>
  page.evaluate(async () => {
    await Promise.all(["800 80px Inter", "italic 500 80px 'FDC Serif'", "500 18px 'JetBrains Mono'"].map((f) => document.fonts.load(f)));
    const card = document.querySelector<HTMLElement>(".card")!;
    const h = document.querySelector("h1")!;
    const say = document.querySelector<HTMLElement>(".say")!;
    const start = Number.parseFloat(h.style.fontSize);
    for (let size = start; size >= start * 0.6; size -= 2) {
      h.style.fontSize = `${size}px`;
      if (card.scrollHeight <= card.clientHeight && h.scrollWidth <= h.clientWidth + 1 && say.offsetTop >= 62) return size;
    }
    throw Error(`The headline doesn’t fit: ${JSON.stringify([card.scrollHeight, card.clientHeight, h.scrollWidth, h.clientWidth, say.offsetTop])}`);
  });

const server = serve(site, 0);
const { browser, shoot, bench, lights, country, close } = await studio();
const failures: string[] = [];
try {
  const base = `http://127.0.0.1:${server.port}`;
  const page = await browser.newPage({ viewport: { width: 1200, height: 630 } });
  for (const j of jobs) {
    const card = cards[j.id]!;
    try {
      const sizes: string[] = [];
      for (const [name, height] of [[j.id, 630], [`${j.id}-wide`, 600]] as const) {
        const shot =
          "country" in card.shot
            ? await country({ size: [2400, height * 2], box: [card.shot.country[0] * 2, (card.shot.country[1] + height - 630) * 2, card.shot.country[2] * 2], extra: recovery.extra, ground: "#07090d" }, "image/png")
            : "machine" in card.shot ? await bench({ ...card.shot.machine, size: [1200, height], ratio: 2, type: "image/png" })
            : "lights" in card.shot ? await lights([2400, height * 2], [card.shot.lights[0] * 2, (card.shot.lights[1] + height - 630) * 2, card.shot.lights[2] * 2], "image/png") : await shoot({ ...card.shot, size: [1200, height], ratio: 2 }, "image/png");
        await page.setViewportSize({ width: 1200, height });
        await page.setContent(html(j, card, base, shot), { waitUntil: "networkidle" });
        const size = await fit(page);
        const path = join(into, `${name}.jpg`);
        await page.screenshot({ path, type: "jpeg", quality: 90 });
        sizes.push(`${Math.round(statSync(path).size / 1024)} KB at ${size}px`);
      }
      console.log(`${j.id.padEnd(10)} ${sizes.join(", wide ")}`);
    } catch (error) {
      failures.push(`${j.id}: ${error instanceof Error ? error.message.split("\n")[0] : String(error)}`);
    }
  }
} finally {
  await close();
  server.stop(true);
}
if (failures.length) {
  console.error(`share: failed\n  ${failures.join("\n  ")}`);
  process.exit(1);
}
