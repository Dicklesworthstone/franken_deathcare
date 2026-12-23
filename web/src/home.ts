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
import { stats, tape, ticks } from "./figures/night";
import { comparisons, percent } from "./figures/nowcast";
import { night } from "./kernel";
import { planUrl, repo } from "./layout";
import { clock, NIGHT } from "./model/shift";
import { embed, grouped, icon, title, type Chapter } from "./parts";

export const chapters: Chapter[] = [twin, company, boundary, custody, evidence, money, atlas, agents, inside].map((c) => c.chapter);
export const homeNav = chapters.map((c) => `<a class="on-${c.id}" href="#${c.id}" data-spy="${c.id}">${c.label}</a>`).join("");

/* ---------- The opening ---------- */
const H1 = "AI agents that can run a funeral company *but can’t sign for the dead*.";
/** Twenty past two in the morning: the cooler is full and a van is on the road. */
const FIRST = 500;
const hours = [0, 180, 360, 540, 720];

const hero = `<section class="hero" data-fig="night">${embed("night", night.entries)}<div class="hero-scene"><picture><source media="(max-width: 860px)" srcset="/media/scene/hero-tall.webp"><img src="/media/scene/hero.webp" width="1920" height="1080" alt="A small town on a December night: a brick funeral home with its windows lit, two vans in the drive, a crematory next door, and a cemetery on the hill behind." fetchpriority="high"></picture><canvas aria-hidden="true"></canvas><div class="pins" aria-hidden="true"></div></div>
<div class="wrap hero-copy"><p class="joint"><i></i>Open source, in Rust, running in this tab</p>
<h1 class="d1">${title(H1)}</h1>
<p class="lede">A flight simulator for funeral companies, from one cooler at two in the morning to a digital twin of 331 million US residents. Agents run the vans, the cooler and the crematory on a Rust engine that seals every entry. ${actCount} acts wait for a person, and the compiler makes sure of it.</p>
<div class="cta"><a class="btn go" href="#shift">Take the 6 am shift${icon("down")}</a><a class="btn" href="#lab">${icon("pin")}Break the national twin</a></div></div>
<div class="wrap deck-wrap"><div class="deck" role="group" aria-label="One night at the practice company">
<div class="deck-time"><button type="button" class="play" data-play aria-pressed="false" aria-label="Play the night">${icon("play")}${icon("pause")}</button><p><b data-clock>${clock(FIRST)}</b><span>One night, as the engine recorded it</span></p>
<div class="night-track"><div class="night-ticks" aria-hidden="true">${ticks(night.entries)}</div><input type="range" data-scrub aria-label="Time of night" min="0" max="${NIGHT}" step="1" value="${FIRST}" style="--p:${(FIRST / NIGHT) * 100}%"><p aria-hidden="true">${hours.map((m) => `<span>${clock(m).replace(":00", "")}</span>`).join("")}</p></div></div>
<div class="deck-tape" data-tape>${tape(night.entries, FIRST)}</div>
<div class="deck-side"><dl class="deck-out" data-stats>${stats(night.entries, FIRST)}</dl><a class="deck-turn" href="#shift">Your shift starts at 6:00 am${icon("right")}</a></div>
<p class="deck-proof" data-proof="${night.output}">${icon("bolt")}<span>${night.records} records, sealed under one digest</span><code>${night.output.slice(0, 16)}…${night.output.slice(-8)}</code></p></div></div></section>`;

/* ---------- Scale ---------- */
const scale = `<ul class="scale-strip wrap reveal">${(
  [
    ["twin", "#lab", "pin", "331M", "residents in the national twin"],
    ["boundary", "#acts", "flame", String(actCount), "acts only a person can sign"],
    ["custody", "#locks", "lock", String(interlockCount), "interlocks nobody can override"],
    ["agents", "#refusals", "shield", String(refusalCount), "refusals that name a next step"],
    ["atlas", "#county", "coins", grouped(countyCount), "counties you can plan for"],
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
    "A company you can wreck in this tab",
    "Eleven moves on a real ledger. Release somebody under the wrong tag, sell a grave twice, dip into the care fund. The engine answers each one in milliseconds.",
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
      .join("")}<p class="ok"><span>Release 1001 to the crematory</span><b>${icon("check")}</b></p></div>`,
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
  ["company", "#day", "third", `Home ${sooner} hours earlier`, "The same cases on the same two retorts, in the best order there is.", `<div class="art-gantt"><p>First come</p>${gantt(day.inOrder)}<p>Exact</p>${gantt(day)}</div>`],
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
    "Trust money to the cent",
    "Deposits and refunds from dated rule files, each with a digest.",
    '<div class="art-flow"><svg viewBox="0 0 300 120" preserveAspectRatio="none"><path class="keep" d="M0 14C120 14 150 6 300 6V38C150 38 120 48 0 48Z"/><path class="trust" d="M0 50C120 50 150 62 300 62V112C150 112 120 106 0 106Z"/></svg><b>Paid</b><b>Seller</b><b>Trust</b></div>',
  ],
];
const versus: [what: string, usual: string, here: string, to: string][] = [
  ["A storm", "Phone calls and guesswork", "331 million residents rerouted, and proof that no plan does better", "#lab"],
  ["Releasing somebody", "A checkbox on a form", "A signature the compiler won’t let an agent make", "#forge"],
  ["The audit trail", "A log table an administrator can edit", "Chained records. Change one bit and the check fails", "#audit"],
  ["Saying no", "“Permission denied”", "A code, the reason, and the command to run next", "#refusals"],
  ["The day’s plan", "A whiteboard and a hunch", "Every possible schedule, compared", "#day"],
  ["A number", "A cell in a spreadsheet", "Its unit, date, evidence and what’s still unknown", "#hidden"],
];
const apart = `<section class="sec apart" id="apart" aria-labelledby="apart-title"><div class="wrap sec-grid"><header class="sec-head reveal"><h2 class="d3" id="apart-title">${title("Built around mistakes *nobody can take back*.")}</h2><div><p class="kicker">Cremate somebody under the wrong name and there is no undo. So the hard limits live in the type system and the ledger, where an agent can’t argue with them. All of it runs below.</p></div></header>
<ul class="bento reveal">${cards.map(([tone, to, size, head, text, art]) => `<li class="on-${tone} ${size}"><a href="${to}"><div class="art" aria-hidden="true">${art}</div><h3>${head}${icon("right")}</h3><p>${text}</p></a></li>`).join("")}</ul>
<div class="versus reveal"><table><thead><tr><td></td><th scope="col">The usual way</th><th scope="col">FrankenDeathcare</th></tr></thead><tbody>${versus.map(([what, usual, here, to]) => `<tr><th scope="row">${what}</th><td>${usual}</td><td><a href="${to}">${here}${icon("right")}</a></td></tr>`).join("")}</tbody></table></div></div></section>`;

/* ---------- Who it is for ---------- */
const people: [tone: string, mark: Parameters<typeof icon>[0], who: string, gets: string, links: [string, string][]][] = [
  ["company", "person", "Owners and operators", "Size a cooler, a night desk or a second retort before you spend the money, for the county you’re in.", [["The planner", "#county"], ["The phones", "#desk"]]],
  ["boundary", "flame", "Funeral directors and embalmers", "Open a packet with the tag match, permits, objections and clock already gathered. The decision is yours, and so is the signature.", [["The acts", "#acts"], ["The interlocks", "#locks"]]],
  ["custody", "pin", "Cemetery superintendents", "One grave, one deed. A second sale of the same space is refused, and marking a space for sale stays your act.", [["Sell a grave twice", "#shift"], ["The acts", "#acts"]]],
  ["money", "coins", "Trustees and controllers", "Follow each prepaid dollar from payment to trust to refund, under a dated edition of the rule.", [["Trust floors", "#florida"], ["Refunds", "#preneed"]]],
  ["evidence", "shield", "Auditors and regulators", "Replay a night and get the same bytes. Read which rule applied, which version, and who acted.", [["Tamper with it", "#audit"], ["The proofs", "#proof"]]],
  ["twin", "pin", "Emergency planners", "See who loses every funeral home when a storm hits or a county goes dark, and how many people a better plan places.", [["The winter", "#lab"], ["Two stops", "#journey"]]],
  ["inside", "search", "Researchers", "Rerun the national question thirteen ways, from pinned public data, and read the solver behind each answer.", [["The runs", "#swing"], ["Five scales", "#scales"]]],
  ["agents", "code", "People who build agents", "A serious business with hard limits to practice on: typed commands, ranked next steps and refusals that teach.", [["The terminal", "#terminal"], ["Refusals", "#refusals"]]],
];
const who = `<section class="sec who" id="who" aria-labelledby="who-title"><div class="wrap sec-grid"><header class="sec-head reveal"><h2 class="d3" id="who-title">${title("For the people who *answer for the outcome*.")}</h2><div><p class="kicker">Eight jobs, and where each one should start.</p></div></header>
<ul class="people-cards reveal">${people.map(([tone, mark, name, gets, links]) => `<li class="on-${tone}">${icon(mark)}<h3>${name}</h3><p>${gets}</p><p class="chips">${links.map(([t, to]) => `<a class="chip" href="${to}">${t}</a>`).join("")}</p></li>`).join("")}</ul></div></section>`;
const close = `<section class="close"><img src="/media/scene/money.webp" width="1600" height="900" alt="" loading="lazy" decoding="async"><div class="wrap reveal"><h2 class="d2">${title("The phone rings *at ten past two*.")}</h2><p class="lede">See what your agent does with it. The code, the registries behind this page and the full design are open.</p><div class="cta"><a class="btn go" href="${repo}">Source on GitHub${icon("out")}</a><a class="btn" href="#shift">Take the shift</a><a class="btn" href="${planUrl}">Read the design</a></div></div></section>`;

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
