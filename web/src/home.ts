/** The page: the opening scene, the national twin, what sets the project apart, the other chapters, and who it is for. */
import * as agents from "./chapters/agents";
import * as atlas from "./chapters/atlas";
import * as boundary from "./chapters/boundary";
import * as company from "./chapters/company";
import * as custody from "./chapters/custody";
import * as evidence from "./chapters/evidence";
import * as inside from "./chapters/inside";
import * as money from "./chapters/money";
import * as twin from "./chapters/twin";
import { actCount, countyCount, interlockCount, refusalCount, tests } from "./data";
import { esc } from "./figures/lib";
import { ran, stats, tape, ticks } from "./figures/night";
import { comparisons, percent } from "./figures/nowcast";
import { night } from "./kernel";
import { heroEnd, planUrl, repo } from "./layout";
import { headline, scopeAt } from "./scope";
import { clock, NIGHT } from "./model/shift";
import { embed, grouped, icon, title, type Chapter } from "./parts";

export const chapters: Chapter[] = [twin, company, boundary, custody, evidence, money, atlas, agents, inside].map((c) => c.chapter);
export const homeNav = chapters.map((c) => `<a class="on-${c.id}" href="#${c.id}" data-spy="${c.id}">${c.label}</a>`).join("");

/* ---------- The opening ---------- */
const H1 = headline;
/** Twenty past two in the morning: the cooler is full and a van is on the road. */
const FIRST = 500;
const hours = [0, 180, 360, 540, 720];

const hero = `<section class="hero" data-fig="night">${embed("night", night.entries)}<div class="hero-scene"><picture><source media="(max-width: 860px)" srcset="/media/scene/hero-tall.webp"><img src="/media/scene/hero.webp" width="1920" height="1080" alt="A small town on a December night: a brick funeral home with its windows lit, two vans in the drive, a crematory next door, and a cemetery on the hill behind." fetchpriority="high"></picture><canvas aria-hidden="true"></canvas><div class="pins" aria-hidden="true"></div></div>
<div class="wrap hero-copy"><p class="joint"><i></i><span data-scope="home">${scopeAt("home")}</span> · Rust in this tab</p>
<h1 class="d1">${title(H1)}</h1>
<p class="lede">Replay a scripted night, take the 6 am shift or explore a separate US map. The full company, Canadian simulation and autonomous agents are research goals. Whether agents improve outcomes is still an open question.</p>
<div class="cta"><a class="btn go" href="#shift">Take the 6 am shift${icon("down")}</a><a class="btn" href="#lab">${icon("pin")}Try the US map</a></div></div>
<div class="wrap deck-wrap"><div class="deck" role="group" aria-label="Scripted Sim replay. The clock only changes the view.">
<div class="deck-time"><button type="button" class="play" data-play aria-pressed="false" aria-label="Play the night">${icon("play")}${icon("pause")}</button><p><b data-clock>${clock(FIRST)}</b><span>Scripted Sim replay · view only</span></p>
<div class="night-track"><div class="night-ticks" aria-hidden="true">${ticks(night.entries)}</div><input type="range" data-scrub aria-label="Time of night" min="0" max="${NIGHT}" step="1" value="${FIRST}" style="--p:${(FIRST / NIGHT) * 100}%"><p aria-hidden="true">${hours.map((m) => `<span>${clock(m).replace(":00", "")}</span>`).join("")}</p></div></div>
<div class="deck-tape" data-tape>${tape(night.entries, FIRST)}</div>
<div class="deck-side"><dl class="deck-out" data-stats>${stats(night.entries, FIRST)}</dl><a class="deck-turn" href="#shift">Your shift starts at 6:00 am${icon("right")}</a></div>
<p class="deck-proof" data-proof="${night.output}">${icon("bolt")}<span data-room="${esc(ran("000 ms"))}"><span>${night.records} records, sealed under one digest</span></span><code>${night.output.slice(0, 16)}…${night.output.slice(-8)}</code></p></div></div></section>`;

/* ---------- Scale ---------- */
// The page holds its first paint until the parser reaches this strip (layout.ts), so the opening is never painted
// half-built: the hero's words sit low in the screen while they are still arriving and rise once they are all in.
const scale = `<ul class="scale-strip wrap reveal" id="${heroEnd}">${(
  [
    ["twin", "#lab", "pin", "331M", "residents modeled at US tract centers"],
    ["boundary", "#acts", "flame", String(actCount), "acts only a person can sign"],
    ["custody", "#locks", "lock", String(interlockCount), "interlocks nobody can override"],
    ["agents", "#refusals", "shield", String(refusalCount), "refusals that name a next step"],
    ["atlas", "#county", "coins", grouped(countyCount), "US county scenarios"],
    ["inside", "#inside", "check", grouped(tests), "tests in the Rust workspace"],
  ] as const
)
  .map(([tone, to, mark, n, what]) => `<li class="on-${tone}"><a href="${to}">${icon(mark)}<b>${n}</b><span>${what}</span></a></li>`)
  .join("")}</ul>`;

/* ---------- What sets it apart ---------- */
const { day } = company;
const last = day.inOrder.makespan;
const gantt = (side: typeof day.inOrder) =>
  [0, 1]
    .map((r) => `<span>${side.cycles.filter((c) => c.retort === r).map((c) => `<i class="${c.hot ? "hot" : ""}" style="left:${((c.start / last) * 100).toFixed(1)}%;width:${(((c.end - c.start) / last) * 100).toFixed(1)}%"></i>`).join("")}</span>`)
    .join("");
const sooner = (last - day.makespan) / 60;
const { cast } = evidence;
const cards: [tone: string, to: string, size: string, head: string, text: string, art: string][] = [
  [
    "company",
    "#shift",
    "big",
    "Test a practice company",
    "Try eleven moves on one Sim ledger. A scripted human supplies the release authority. Restart the shift to discard your changes.",
    `<div class="art-shift">${(
      [
        ["Release 1001 under 1002’s tag", 121],
        ["Release 1002 despite the objection", 128],
        ["Squeeze a fourth person into three bays", 123],
        ["Sell grave 214 a second time", 134],
        ["Borrow $50,000 from the care fund", 142],
      ] as const
    )
      .map(([what, code]) => `<p><span>${what}</span><b>${code}</b></p>`)
      .join("")}<p class="ok"><span>Sim release of 1001 to the crematory</span><b>${icon("check")}</b></p></div>`,
  ],
  [
    "boundary",
    "#forge",
    "mid",
    "A signature agents can’t forge",
    "A human act is its own Rust type with a sealed field. Code that fakes one doesn’t compile.",
    `<div class="art-forge"><pre><i>1</i><b>let</b> act: HumanAct&lt;DispositionReleased&gt;
<i>2</i>    = agent_effect.<b>into</b>();</pre><p><b>error[E0277]</b> the trait bound isn’t satisfied</p><span class="seal">${icon("flame")}</span></div>`,
  ],
  ["company", "#day", "third", `${sooner} hours saved in this example`, "Earliest finish for these jobs on two modeled retorts, compared with the input order.", `<div class="art-gantt"><p>First come</p>${gantt(day.inOrder)}<p>Exact</p>${gantt(day)}</div>`],
  [
    "evidence",
    "#nowcast",
    "third",
    "Replaying US death reports",
    `Mean absolute percentage error on ${cast.n} historical weeks. We chose the six-week lag after comparing several lags.`,
    `<div class="art-miss">${comparisons(cast).map(({ key, label, value }) =>
      `<p class="${key}"><i style="--h:${Math.min(100, (value ?? 0) * 100)}%"></i><b>${percent(value)}</b><span>${label}</span></p>`
    ).join("")}</div>`,
  ],
  [
    "money",
    "#florida",
    "third",
    "Model trust deposits",
    "Calculate example deposits and refunds under dated rules. No funds move.",
    '<div class="art-flow"><svg viewBox="0 0 300 120" preserveAspectRatio="none"><path class="keep" d="M0 14C120 14 150 6 300 6V38C150 38 120 48 0 48Z"/><path class="trust" d="M0 50C120 50 150 62 300 62V112C150 112 120 106 0 106Z"/></svg><b>Paid</b><b>Seller</b><b>Trust</b></div>',
  ],
];
const versus: [what: string, usual: string, here: string, to: string][] = [
  ["A storm", "US tract centers and rounded listing cells", "Maximum modeled recovery inside ten miles for the extra room you set", "#lab"],
  ["Releasing somebody", "A scripted Sim request", "A signature the compiler won’t let an agent make", "#forge"],
  ["The audit trail", "A practice ledger in memory", "Chained records. Change one bit and the check fails", "#audit"],
  ["Saying no", "“Permission denied”", "A code, the reason, and the command to run next", "#refusals"],
  ["The day’s plan", "Three to eight simulated cases", "Earliest finish, then lowest modeled fuel use", "#day"],
  ["A number", "A synthetic county count", "Its unit, date, evidence and what’s still unknown", "#hidden"],
];
const apart = `<section class="sec apart" id="apart" aria-labelledby="apart-title"><div class="wrap sec-grid"><header class="sec-head reveal"><h2 class="d3" id="apart-title">${title("Built around mistakes *nobody can take back*.")}</h2><div><p class="kicker">Cremate somebody under the wrong name and there is no undo. So the hard limits live in the type system and the ledger, where an agent can’t argue with them. Explore the code examples and try the Sim checks below.</p></div></header>
<ul class="bento reveal">${cards.map(([tone, to, size, head, text, art]) => `<li class="on-${tone} ${size}"><a href="${to}"><div class="art" aria-hidden="true">${art}</div><h3>${head}${icon("right")}</h3><p>${text}</p></a></li>`).join("")}</ul>
<div class="versus reveal"><table><thead><tr><td></td><th scope="col">What you start with</th><th scope="col">What the exercise shows</th></tr></thead><tbody>${versus.map(([what, usual, here, to]) => `<tr><th scope="row">${what}</th><td>${usual}</td><td><a href="${to}">${here}${icon("right")}</a></td></tr>`).join("")}</tbody></table></div></div></section>`;

/* ---------- Who it is for ---------- */
const people: [tone: string, mark: Parameters<typeof icon>[0], who: string, gets: string, links: [string, string][]][] = [
  ["company", "person", "Owners and operators", "Test assumptions in separate cooler, night desk and retort exercises.", [["The planner", "#county"], ["The phones", "#desk"]]],
  ["boundary", "flame", "Funeral directors and embalmers", "Inspect the evidence a person would need to review, from tag matches to permits and objections.", [["The acts", "#acts"], ["The interlocks", "#locks"]]],
  ["custody", "pin", "Cemetery superintendents", "One grave, one deed. A second sale of the same space is refused, and marking a space for sale stays your act.", [["Sell a grave twice", "#shift"], ["The acts", "#acts"]]],
  ["money", "coins", "Trustees and controllers", "Follow each prepaid dollar from payment to trust to refund, under a dated edition of the rule.", [["Trust floors", "#florida"], ["Refunds", "#preneed"]]],
  ["evidence", "shield", "Auditors and regulators", "Replay a night and get the same bytes. Read which rule applied, which version, and who acted.", [["Tamper with it", "#audit"], ["The proofs", "#proof"]]],
  ["twin", "pin", "Emergency planners", "Model which tracts lose nearby listings in a storm and how many residents could regain proximity.", [["The winter", "#lab"], ["Two stops", "#journey"]]],
  ["inside", "search", "Researchers", "Compare thirteen precomputed road studies and inspect the assumptions behind each answer.", [["The runs", "#swing"], ["Five scales", "#scales"]]],
  ["agents", "code", "People who build agents", "Try typed commands in a Sim terminal and inspect refusals. Autonomous policies are planned.", [["The terminal", "#terminal"], ["Refusals", "#refusals"]]],
];
const who = `<section class="sec who" id="who" aria-labelledby="who-title"><div class="wrap sec-grid"><header class="sec-head reveal"><h2 class="d3" id="who-title">${title("For the people who *answer for the outcome*.")}</h2><div><p class="kicker">Eight jobs, and where each one should start.</p></div></header>
<ul class="people-cards reveal">${people.map(([tone, mark, name, gets, links]) => `<li class="on-${tone}">${icon(mark)}<h3>${name}</h3><p>${gets}</p><p class="chips">${links.map(([t, to]) => `<a class="chip" href="${to}">${t}</a>`).join("")}</p></li>`).join("")}</ul></div></section>`;
const close = `<section class="close"><img src="/media/scene/money.webp" width="1600" height="900" alt="" loading="lazy" decoding="async"><div class="wrap reveal"><h2 class="d2">${title("The phone rings *at ten past two*.")}</h2><p class="lede">Try the shift yourself. Explore the code, the registries and the design for future agent experiments.</p><div class="cta"><a class="btn go" href="${repo}">Source on GitHub${icon("out")}</a><a class="btn" href="#shift">Take the shift</a><a class="btn" href="${planUrl}">Read the design</a></div></div></section>`;

export const home = (urls: { refusals: string; verbs: string; twin: string }) =>
  hero +
  scale +
  twin.render(urls.twin) +
  apart +
  company.render() +
  boundary.render() +
  custody.render() +
  evidence.render() +
  money.render() +
  atlas.render() +
  agents.render(urls) +
  inside.render() +
  who +
  close;
