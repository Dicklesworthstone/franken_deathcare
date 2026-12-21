/**
 * Renders the share images: media/share/<id>.jpg (1200x630, Open Graph) and <id>-wide.jpg (1200x600, X)
 * for the overview and each chapter. Every card is a fresh photograph of the miniature (src/stills.ts) or the
 * county lights, the chapter's headline, and one of its real figures drawn from the same data as the page.
 *
 *   bun run build && CHROME=/path/to/chrome bun src/share.ts [ids...]
 *
 * SHARE_OUT picks another folder while a card is being designed.
 */
import { existsSync, mkdirSync, readdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import type { Page } from "playwright-core";
import { actViews } from "./chapters/boundary";
import { gateCount, gatesPassed, preneedEdition, refusals } from "./data";
import { view as preneedView } from "./figures/preneed";
import { TONE } from "./figures/refusals";
import { chapters } from "./home";
import { escape, mark, origin } from "./layout";
import { schedules } from "./model/custody";
import { simulate, YEARS } from "./model/night";
import { ICONS, title } from "./parts";
import { serve } from "./serve";
import { studio, type Still } from "./stills";

const root = resolve(import.meta.dir, "..");
const site = join(root, "out");
const into = resolve(root, process.env.SHARE_OUT ?? "media/share");
const only = new Set(process.argv.slice(2));
if (!existsSync(join(site, "index.html"))) throw Error(`${site} has no build: run \`bun run build\` first.`);
mkdirSync(into, { recursive: true });

interface Card {
  /** The photograph, or the county lights: left edge, top and width of the country. */
  shot: Omit<Still, "size"> | { lights: [number, number, number] };
  /** Widest the headline may be, and the size it starts from. */
  width: number;
  size: number;
  /** Below the headline. */
  body: string;
  /** Over the photograph. */
  over?: string;
}

/* ---------- The figures ---------- */
const flame = `<svg viewBox="0 0 24 24">${ICONS.flame}</svg>`;
const acts = `<div class="flames">${[...actViews].sort((a, b) => Number(b.irreversible) - Number(a.irreversible)).map((a) => `<i class="${a.irreversible ? "irr" : ""}">${flame}</i>`).join("")}</div><p class="cap"><b class="hot">${actViews.filter((a) => a.irreversible).length}</b> of the ${actViews.length} acts kept for people can’t be undone.</p>`;

const lever = { calls: 900, crews: 2, bays: 14 };
const run = simulate(lever);
const more = simulate({ ...lever, bays: 16 });
const weeks = Array.from({ length: YEARS * 52 }, (_, i) => {
  const [y, w] = [Math.floor(i / 52), i % 52];
  const from = y * 365 + w * 7;
  const most = Math.max(...run.peak.subarray(from, w === 51 ? (y + 1) * 365 : from + 7));
  return `<i class="${most > lever.bays ? "over" : most > lever.bays * 0.8 ? "full" : ""}"></i>`;
}).join("");
const staffing = `<div class="glass staff"><div><b>${Math.round(run.over)}<s></s><em>${Math.round(more.over)}</em></b><span>days a year with more people than bays, after adding two bays</span></div><div class="weeks">${weeks}</div></div><p class="cap">Ten simulated years, week by week. Red weeks ran out of room.</p>`;

const HOURS = 72;
const stays = `<div class="glass stays">${schedules.S1.map((s) => {
  const pct = (h: number) => `${(h / HOURS) * 100}%`;
  const warm = s.cold - s.intake;
  return `<p><b>Person ${s.unit}</b><span>${warm > 0 ? `<i class="${warm > 24 ? "hot" : "warm"}" style="left:${pct(s.intake)};width:${pct(warm)}">${warm} h</i>` : ""}<i style="left:${pct(s.cold)};width:${pct(s.release - s.cold)}"></i></span></p>`;
}).join("")}</div><p class="cap"><b class="no">30 hours</b> outside refrigeration. The daily totals never showed it.</p>`;

const strength = (name: string, n: number, on = false) => `<p class="${on ? "on" : ""}"><i>${Array.from({ length: 5 }, (_, i) => `<u class="${i < n ? "lit" : ""}"></u>`).join("")}</i>${name}</p>`;
const evidence = `<div class="glass meet">${strength("Measured", 5)}<b>+</b>${strength("Unscored model", 2)}<b>=</b>${strength("Unscored model", 2, true)}</div><p class="cap">Combining claims can’t make a weak one look strong.</p>`;

const money = `<div class="flow glass">${preneedView({ price: 10000, plan: "parts", earnings: 0, cancel: "first-year" }, preneedEdition).split('<p class="flow-why">')[0]}</div><p class="cap">A $10,000 plan in installments, canceled in its first year.</p>`;

const mosaic = `<div class="mosaic">${[...refusals]
  .sort((a, b) => a.code - b.code)
  .map((r) => `<i class="${TONE[r.recovery]}"></i>`)
  .join("")}</div><p class="cap"><b>${refusals.length}</b> refusals, colored by how an agent recovers from each one.</p>`;

const stages: [string, boolean][] = [["First call", false], ["Cooler", false], ["Human act", false], ["Hand-off", true], ["Service", false], ["Cash and trust", false], ["Replay", true], ["Receipt", true]];
const progress = `<div class="glass stages">${stages.map(([name, real]) => `<p class="${real ? "real" : ""}"><i></i>${name}</p>`).join("")}</div><p class="cap"><b>3</b> of 8 demonstration stages are real. <b>${gatesPassed}</b> of ${gateCount} gate records have passed.</p>`;

const pin = (x: number, y: number, tone: string, head: string, text: string) => `<div class="pin ${tone}" style="left:${x}px;top:${y}px"><b>${head}</b><span>${text}</span></div>`;

const cards: Record<string, Card> = {
  home: {
    shot: { look: "hero", shift: [0.125, 0.05], fov: 26, exposure: 1.3 },
    width: 620,
    size: 72,
    body: "",
    over: pin(1062, 262, "sign", "Release to cremation", "Waits for a signature") + pin(776, 330, "may", "The agent", "Books crews and bays") + pin(812, 176, "sign", "Sell a grave", "Waits for a signature"),
  },
  company: { shot: { look: "company", shift: [0.24, -0.1] }, width: 560, size: 78, body: staffing },
  boundary: { shot: { look: "door", shift: [0.17, -0.09] }, width: 640, size: 104, body: acts },
  custody: { shot: { look: "cooler", shift: [0.22, -0.06] }, width: 560, size: 84, body: stays },
  evidence: { shot: { look: "street", shift: [0.15, -0.1] }, width: 640, size: 88, body: evidence },
  money: { shot: { look: "cemetery", shift: [0.18, -0.13] }, width: 760, size: 64, body: money },
  atlas: { shot: { lights: [500, 122, 672] }, width: 430, size: 64, body: '<p class="cap long">One light per US county, as bright as the number of residents who died there in a year.</p><p class="credit">Deaths: US Census Bureau, Vintage 2025. Listings: © OpenStreetMap contributors (ODbL) and Overture Maps Foundation.</p>' },
  agents: { shot: { look: "office", shift: [0.2, -0.12] }, width: 660, size: 80, body: mosaic },
  progress: { shot: { look: "plan", shift: [0.12, -0.06], exposure: 1.15 }, width: 640, size: 80, body: progress },
};

const jobs = [
  { id: "home", number: "", label: "Open source, in development", headline: "AI agents that can run a funeral company *but can’t sign for the dead*." },
  ...chapters.map((c) => ({ id: c.id, number: c.number, label: c.label, headline: c.title })),
].filter((j) => !only.size || only.has(j.id));
for (const j of jobs) if (!cards[j.id]) throw Error(`No card for ${j.id}`);

/* ---------- The card ---------- */
const style = `
body{position:relative;width:1200px;height:100vh;overflow:hidden;background:#07090d;font-size:20px;line-height:1.4}
body::after{opacity:.05}
.shot,.shade{position:absolute;inset:0;width:100%;height:100%;object-fit:cover;max-width:none}
.shade{background:linear-gradient(90deg,rgb(7 9 13/.93) 0%,rgb(7 9 13/.72) 34%,transparent 64%),linear-gradient(0deg,rgb(7 9 13/.94) 0%,rgb(7 9 13/.6) 30%,transparent 56%),linear-gradient(180deg,rgb(7 9 13/.7),transparent 24%)}
.is-atlas .shade{background:none}
.is-home .shade{background:linear-gradient(90deg,rgb(7 9 13/.94) 0%,rgb(7 9 13/.78) 38%,transparent 66%),linear-gradient(0deg,rgb(7 9 13/.6),transparent 26%),linear-gradient(180deg,rgb(7 9 13/.7),transparent 24%)}
.edge{position:absolute;left:0;right:0;bottom:0;height:7px;background:linear-gradient(90deg,var(--company),var(--boundary),var(--custody),var(--evidence),var(--money),var(--atlas),var(--agents),var(--progress))}
.chapter .edge{background:linear-gradient(90deg,var(--c),color-mix(in srgb,var(--c) 30%,transparent))}
.card{position:absolute;inset:44px 56px 50px;display:flex;flex-direction:column}
.row{display:flex;align-items:center;justify-content:space-between}
.brand{gap:13px;font-size:28px}
.brand .mark{width:42px;height:42px}
.url{font:500 19px/1 var(--mono);color:#c3c8d3;letter-spacing:-.02em}
.say{margin-top:auto}
.is-home .say{margin-block:auto}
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
.staff{display:grid;grid-template-columns:290px 1fr;gap:26px;align-items:center}
.staff b{display:flex;align-items:center;gap:14px;font-size:50px;font-weight:800;line-height:1;letter-spacing:-.05em;color:var(--no)}
.staff s{width:40px;height:3px;background:linear-gradient(90deg,var(--no),var(--ok))}
.staff div>span{display:block;margin-top:9px;color:#c3c8d3;font-size:17px;line-height:1.32}
.staff em{font-style:normal;color:var(--ok)}
.staff .weeks{display:grid;grid-template-columns:repeat(52,1fr);gap:3px}
.weeks i{aspect-ratio:1;border-radius:2px;background:rgb(124 196 255/.2)}
.weeks .full{background:#f0ab49}.weeks .over{background:#ff6f78}
.stays{display:grid;gap:10px;width:640px;margin-bottom:0}
.stays p{display:grid;grid-template-columns:92px 1fr;align-items:center;font-size:17px;color:#c3c8d3}
.stays span{position:relative;height:25px;border-radius:8px;background:rgb(255 255 255/.05)}
.stays i{position:absolute;inset-block:0;display:grid;place-items:center;border-radius:8px;background:linear-gradient(90deg,#2fa99d,#56dccd);font-style:normal;font-weight:700;font-size:15px;color:#fff}
.stays .hot{background:repeating-linear-gradient(115deg,rgb(255 138 143/.75) 0 8px,rgb(255 138 143/.45) 8px 16px)}
.stays .warm{background:rgb(247 185 85/.4)}
.meet{display:flex;align-items:center;justify-content:space-between;padding:24px 34px;font-size:23px;font-weight:650;letter-spacing:-.02em}
.meet>b{color:#969eae;font-size:36px;font-weight:500}
.meet p{display:grid;gap:12px}
.meet i{display:flex;gap:6px}
.meet u{width:42px;height:15px;border-radius:4px;background:rgb(196 210 240/.17)}
.meet .lit{background:#e3def9}
.meet .on{color:var(--c)}.meet .on .lit{background:var(--c);box-shadow:0 0 18px color-mix(in srgb,var(--c) 60%,transparent)}
.flow{display:block;min-height:0;padding:34px 22px 14px 24px}
.flow .sankey{height:170px;padding-right:176px}
.flow .sankey .l,.flow .sankey .m{display:flex;align-items:baseline;gap:9px;transform:translateY(calc(-100% - 2px))}
.flow .sankey .m{left:calc((100% - 176px)*.46 + 26px);transform:translateY(9px)}.flow .sankey .m b{color:#fff}.flow .sankey .m span{color:#f4f1ea}.flow .sankey .r:not(.refund){transform:translateY(-24px)}.flow .sankey .r{left:calc(100% - 164px)}
.flow .sankey p span{font-size:17px}.flow .sankey p b{font-size:24px}.flow .sankey p.refund b{font-size:34px}
.flow .sankey .keep{fill:rgb(247 185 85/.62)}.flow .sankey .trust{fill:rgb(116 227 159/.58)}
.mosaic{grid-template-columns:repeat(60,1fr);gap:4px}
.mosaic i{border-radius:3.5px}
.stages{display:grid;grid-template-columns:repeat(8,1fr);padding:22px 8px 18px}
.stages p{position:relative;display:grid;justify-items:center;gap:11px;color:#969eae;font-size:17px;font-weight:600;letter-spacing:-.02em}
.stages p+p::before{content:"";position:absolute;top:20px;right:calc(50% + 25px);width:calc(100% - 50px);border-top:3px dashed rgb(196 210 240/.3)}
.stages i{width:42px;height:42px;margin:0;border:3px dashed rgb(196 210 240/.36);border-radius:50%}
.stages .real{color:#fff}
.stages .real i{border:3px solid var(--c);background:radial-gradient(circle,var(--c) 30%,color-mix(in srgb,var(--c) 20%,transparent) 34%);box-shadow:0 0 34px color-mix(in srgb,var(--c) 60%,transparent)}
`;
const homeCss = readdirSync(site).find((f) => /^home\.\w+\.css$/.test(f))!;
const html = (j: (typeof jobs)[number], card: Card, base: string, shot: string) => `<!doctype html><html lang="en"><head><meta charset="utf-8"><link rel="stylesheet" href="${base}/site.css"><link rel="stylesheet" href="${base}/${homeCss}"><style>${style}</style></head>
<body class="is-${j.id}${j.number ? ` chapter on-${j.id}` : ""}"><img class="shot" src="${shot}" alt=""><div class="shade"></div><div class="edge"></div>${card.over ?? ""}
<div class="card"><div class="row"><p class="brand">${mark}<span>Franken<b>Deathcare</b></span></p><p class="url">${new URL(origin).host}${j.number ? `/${j.id}` : ""}</p></div>
<div class="say"><p class="joint"><i></i>${j.number ? `<b>${j.number}</b>` : ""}${escape(j.label)}</p><h1 style="max-width:${card.width}px;font-size:${card.size}px">${title(j.headline)}</h1></div>${card.body}</div></body></html>`;

/** Lowers the headline's size until the card holds everything and no word is wider than its column. */
const fit = (page: Page) =>
  page.evaluate(async () => {
    await Promise.all(["800 80px Inter", "italic 500 80px 'Source Serif'", "500 18px 'JetBrains Mono'"].map((f) => document.fonts.load(f)));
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
const { browser, shoot, lights, close } = await studio();
const failures: string[] = [];
try {
  const base = `http://localhost:${server.port}`;
  const page = await browser.newPage({ viewport: { width: 1200, height: 630 } });
  for (const j of jobs) {
    const card = cards[j.id]!;
    try {
      const sizes: string[] = [];
      for (const [name, height] of [[j.id, 630], [`${j.id}-wide`, 600]] as const) {
        const shot =
          "lights" in card.shot ? await lights([2400, height * 2], [card.shot.lights[0] * 2, (card.shot.lights[1] + height - 630) * 2, card.shot.lights[2] * 2], "image/png") : await shoot({ ...card.shot, size: [1200, height], ratio: 2 }, "image/png");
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
