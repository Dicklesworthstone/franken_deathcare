/** The page: the opening scene, what sets the project apart, the eight chapters, and who it is for. */
import * as agents from "./chapters/agents";
import * as atlas from "./chapters/atlas";
import * as boundary from "./chapters/boundary";
import * as company from "./chapters/company";
import * as custody from "./chapters/custody";
import * as evidence from "./chapters/evidence";
import * as money from "./chapters/money";
import * as progress from "./chapters/progress";
import { actCount, interlockCount, refusalCount, refusals, tests } from "./data";
import { current } from "./figures/_lever";
import { clock, readout, ticks } from "./figures/night";
import { TONE } from "./figures/refusals";
import { planUrl, readmeUrl, repo } from "./layout";
import { busiest, NIGHT } from "./model/night";
import { grouped, icon, range, title, type Chapter } from "./parts";

export const chapters: Chapter[] = [company, boundary, custody, evidence, money, atlas, agents, progress].map((c) => c.chapter);
export const homeNav = chapters.map((c) => `<a class="on-${c.id}" href="#${c.id}" data-spy="${c.id}">${c.label}</a>`).join("");

/* ---------- The opening ---------- */
const H1 = "AI agents that can run a funeral company *but can’t sign for the dead*.";
const FIRST = 150;
const { lever, result } = current();
const night = busiest(result.cases);

const hero = `<section class="hero" data-fig="night"><div class="hero-scene"><picture><source media="(max-width: 860px)" srcset="/media/scene/hero-tall.webp"><img src="/media/scene/hero.webp" width="1920" height="1080" alt="A model town at night: a funeral home with its cooler room open to view, a crematory with one lamp lit over its door, and a cemetery on the hill behind." fetchpriority="high"></picture><canvas aria-hidden="true"></canvas><div class="pins" aria-hidden="true"></div></div>
<div class="wrap hero-copy"><p class="joint"><i></i>Open source, in development</p>
<h1 class="d1">${title(H1)}</h1>
<p class="lede">FrankenDeathcare is a simulation of funeral homes, crematories and cemeteries, being built for AI agents to run. The agent books crews, coolers and capital. ${actCount} kinds of act, such as releasing a person to cremation, wait for a human signature, and the Rust compiler enforces that today.</p>
<div class="cta"><a class="btn go" href="#ask">Ask the agent for something${icon("down")}</a><a class="btn" href="${repo}">Source on GitHub${icon("out")}</a></div></div>
<div class="wrap deck-wrap"><div class="deck" role="group" aria-label="Staff a small funeral company">
<div class="deck-time"><button type="button" class="play" data-play aria-pressed="false" aria-label="Play the night">${icon("play")}${icon("pause")}</button><p><b data-clock>${clock(FIRST)}</b><span>The busiest night in ten simulated years</span></p>
<div class="night-track"><div class="night-ticks" aria-hidden="true">${ticks(night)}</div><input type="range" data-scrub aria-label="Time of night" min="0" max="${NIGHT}" step="1" value="${FIRST}" style="--p:${(FIRST / NIGHT) * 100}%"><p aria-hidden="true"><span>22:00</span><span>02:00</span><span>06:00</span></p></div></div>
<div class="deck-levers">${range("crews", "On call", 1, 4, 1, lever.crews, `${lever.crews} crews`)}${range("bays", "Cooler", 4, 24, 1, lever.bays, `${lever.bays} bays`)}${range("calls", "Calls a year", 200, 1500, 50, lever.calls, String(lever.calls))}</div>
<dl class="deck-out" data-out aria-live="polite">${readout()}</dl></div>
<p class="deck-note">A small stand-in with invented inputs, computed in this page. The project’s own company simulation is still being built.</p></div></section>`;

/* ---------- Scale ---------- */
const scale = `<ul class="scale-strip wrap reveal">${(
  [
    ["boundary", "#acts", "flame", String(actCount), "acts only a person can sign"],
    ["custody", "#locks", "lock", String(interlockCount), "interlocks nobody can override"],
    ["agents", "#refusals", "shield", String(refusalCount), "refusals that name a next step"],
    ["atlas", "#atlas", "pin", "440,011", "listings joined in the atlas"],
    ["progress", "#progress", "check", grouped(tests), "tests in the Rust workspace"],
  ] as const
)
  .map(([tone, to, mark, n, what]) => `<li class="on-${tone}"><a href="${to}">${icon(mark)}<b>${n}</b><span>${what}</span></a></li>`)
  .join("")}</ul>`;

/* ---------- What sets it apart ---------- */
const mosaic = [...refusals]
  .sort((a, b) => a.code - b.code)
  .map((r) => `<i class="${TONE[r.recovery]}"></i>`)
  .join("");
const tracks: [tag: string, at: number, warm: number, cold: number][] = [
  ["A", 4, 0, 60],
  ["B", 9, 0, 58],
  ["C", 16, 34, 34],
  ["D", 40, 0, 44],
];
const cards: [tone: string, to: string, size: string, head: string, text: string, art: string][] = [
  [
    "boundary",
    "#forge",
    "big",
    "A signature the agent can’t forge",
    "A human act is a Rust type with a sealed field. Code that tries to build one, or to turn an agent’s action into one, doesn’t compile.",
    `<div class="art-forge"><pre><i>1</i><b>let</b> act: HumanAct&lt;DispositionReleased&gt;
<i>2</i>    = agent_effect.<b>into</b>();</pre><p><b>error[E0277]</b> the trait bound isn’t satisfied</p><span class="seal">${icon("flame")}</span></div>`,
  ],
  [
    "custody",
    "#counts",
    "mid",
    "A record for every person",
    "Tag, place, temperature and clock. A plan that puts one person at risk is refused, whatever it saves.",
    `<div class="art-tracks">${tracks.map(([tag, at, warm, cold]) => `<p><b>${tag}</b><span>${warm ? `<i class="hot" style="left:${at}%;width:${warm}%">30 h</i>` : ""}<i style="left:${at + warm}%;width:${cold}%"></i></span></p>`).join("")}</div>`,
  ],
  [
    "evidence",
    "#combine",
    "third",
    "Guesses stay marked",
    "Combine a measurement with a guess and the result is a guess.",
    '<div class="art-meet"><p><i style="--n:5"></i>Measured</p><p><i style="--n:2"></i>Unscored model</p><p class="both"><i style="--n:2"></i>Unscored model</p></div>',
  ],
  [
    "money",
    "#preneed",
    "third",
    "Trust money to the cent",
    "Deposits, caps and refunds come from dated rule files.",
    '<div class="art-flow"><svg viewBox="0 0 300 120" preserveAspectRatio="none"><path class="keep" d="M0 14C120 14 150 6 300 6V38C150 38 120 48 0 48Z"/><path class="trust" d="M0 50C120 50 150 62 300 62V112C150 112 120 106 0 106Z"/></svg><b>Paid</b><b>Seller</b><b>Trust</b></div>',
  ],
  ["agents", "#refusals", "third", "A next step in every refusal", `${refusalCount} codes, colored by how to recover.`, `<div class="art-mosaic">${mosaic}</div>`],
];
const apart = `<section class="sec apart" id="apart" aria-labelledby="apart-title"><div class="wrap sec-grid"><header class="sec-head reveal"><h2 class="d3" id="apart-title">${title("Built around mistakes *nobody can take back*.")}</h2><div><p class="kicker">A person cremated under the wrong name, or trust money spent early, can’t be put right afterwards. Each safeguard below has a working figure further down.</p></div></header>
<ul class="bento reveal">${cards.map(([tone, to, size, head, text, art]) => `<li class="on-${tone} ${size}"><a href="${to}"><div class="art" aria-hidden="true">${art}</div><h3>${head}${icon("right")}</h3><p>${text}</p></a></li>`).join("")}</ul></div></section>`;

/* ---------- Who it is for ---------- */
const people: [tone: string, mark: Parameters<typeof icon>[0], who: string, gets: string, links: [string, string][]][] = [
  ["company", "person", "Owners and operators", "Try a second retort, a new on-call schedule or an acquisition over simulated years before you spend the money.", [["Staffing", "#staffing"], ["Horizons", "#horizon"]]],
  ["boundary", "flame", "Funeral directors and embalmers", "Open a packet with the tag match, permits, objections and clock already gathered. Then sign it, or don’t.", [["The packet", "#acts"], ["The interlocks", "#locks"]]],
  ["custody", "pin", "Cemetery superintendents", "See which spaces have conflicting records before anyone sells one. Marking a space for sale stays your act.", [["Custody", "#counts"], ["80 years of care", "#horizon"]]],
  ["money", "coins", "Trustees and controllers", "Follow each preneed dollar from payment to trust to refund, under a dated edition of the rule.", [["Refunds", "#preneed"], ["Waiting periods", "#waiting"]]],
  ["evidence", "shield", "Auditors and regulators", "Replay a run and get the same bytes. Read which rule was applied, which version, and who acted.", [["Evidence", "#combine"], ["Replies", "#envelope"]]],
  ["agents", "code", "People who build agents", "Practice in a serious business with hard limits: typed commands, and refusals that say what to do next.", [["Commands", "#commands"], ["Refusals", "#refusals"]]],
];
const who = `<section class="sec who" id="who" aria-labelledby="who-title"><div class="wrap sec-grid"><header class="sec-head reveal"><h2 class="d3" id="who-title">${title("For the people who *answer for the outcome*.")}</h2><div><p class="kicker">This is what the finished system is for. The <a class="txt" href="#progress">progress chapter</a> says which parts exist today.</p></div></header>
<ul class="people-cards reveal">${people.map(([tone, mark, name, gets, links]) => `<li class="on-${tone}">${icon(mark)}<h3>${name}</h3><p>${gets}</p><p class="chips">${links.map(([t, to]) => `<a class="chip" href="${to}">${t}</a>`).join("")}</p></li>`).join("")}</ul></div></section>`;
const close = `<section class="close"><img src="/media/scene/money.webp" width="1600" height="900" alt="" loading="lazy" decoding="async"><div class="wrap reveal"><h2 class="d2">${title("Read the plan, *then argue with it*.")}</h2><p class="lede">The code, the registries behind this page and the full design are public. If you run a funeral home, hold a trust, inspect cemeteries or build agents, tell the project where the plan is wrong.</p><div class="cta"><a class="btn go" href="${repo}">Source on GitHub${icon("out")}</a><a class="btn" href="${planUrl}">Read the plan</a><a class="btn" href="${readmeUrl}">Start with the README</a></div></div></section>`;

export const home = (urls: { refusals: string; verbs: string }) =>
  hero +
  scale +
  apart +
  company.render() +
  boundary.render() +
  custody.render() +
  evidence.render() +
  money.render() +
  atlas.render() +
  agents.render(urls) +
  progress.render() +
  who +
  close;
