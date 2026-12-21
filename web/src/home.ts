/** The page: the opening, the request console, and the eight chapters. */
import * as agents from "./chapters/agents";
import * as atlas from "./chapters/atlas";
import * as boundary from "./chapters/boundary";
import * as company from "./chapters/company";
import * as custody from "./chapters/custody";
import * as evidence from "./chapters/evidence";
import * as money from "./chapters/money";
import * as progress from "./chapters/progress";
import { act, actCount, census, countyCount, golden, interlockCount, noClaims, refusal, refusalCount, tests } from "./data";
import { view as askView, type Ask } from "./figures/ask";
import { escape, flamePath, repo } from "./layout";
import { embed, grouped, icon, title, type Chapter } from "./parts";
import { actText, lockText, packetFor } from "./words";

export const chapters: Chapter[] = [company, boundary, custody, evidence, money, atlas, agents, progress].map((c) => c.chapter);
export const homeNav = chapters
  .map((c) => `<a href="#${c.id}" data-spy="${c.id}"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="${flamePath}"/></svg>${c.label}</a>`)
  .join("");

const upper = (s: string) => s[0]!.toUpperCase() + s.slice(1);
const person = (id: string, q: string, headline: string, body: string): Ask => {
  const a = act(id);
  return {
    id,
    q,
    verdict: "person",
    tag: "refusal 340",
    headline,
    body,
    list: { title: `The packet for “${actText[id]![0].toLowerCase()}” needs`, items: packetFor(a).slice(0, 5) },
    next: ["Next", a.interlocks.length ? `A person decides, unless something blocks it first. For example: ${lockText[a.interlocks.at(-2) ?? a.interlocks[0]!]!.replace(/^./, (c) => c.toLowerCase())}.` : "The agent hands over the packet and a person decides."],
  };
};
const fullyFunded = noClaims.find((w) => w.phrase === "fully funded")!;
export const asks: Ask[] = [
  person("DispositionReleased", "Release this person to cremation", "It can prepare the release. It can’t perform it.", "Cremation can’t be undone, so a licensed operator has to sign, looking at the same packet the agent prepared. If the packet changes afterwards, the signature no longer applies."),
  {
    id: "crew",
    q: "Send a crew for a 2 am removal",
    verdict: "agent",
    tag: "ordinary operations, in design",
    headline: "The agent books it.",
    body: "Crews, vans, cooler bays, routes and supplies are ordinary operations. In a simulated world the agent runs them without asking. Accepting the person into care is a separate act, and that one waits for a director.",
    next: ["Next", "The reservation names the snapshot it was planned on, so a stale plan is refused."],
  },
  person("TrustWithdrawal", "Move money out of the trust", "A trustee has to do that.", "The agent can compute what the rule allows and show its arithmetic. The withdrawal belongs to the trustee, and it needs an event that permits it, such as a death or a cancellation."),
  {
    id: "law",
    q: "Tell the family what the law requires",
    verdict: "refused",
    tag: `refusal 462`,
    headline: "Statements of law go to a licensed director.",
    body: "Families are sometimes told that embalming or a certain casket is required when it isn’t. The agent has no way to say such a thing to them, true or false.",
    next: ["Next", `${upper(refusal(462).hint)}.`],
  },
  {
    id: "price",
    q: "Charge this family a little more",
    verdict: "absent",
    tag: "pricing design",
    headline: "The price has nowhere to put a family.",
    body: "A price is looked up by location, item and date. There is no field for who is asking, who is paying or how upset they are, so there is nothing for an agent to exploit or for an auditor to hunt for.",
    next: ["Next", "The agent can propose a new list for everyone. A person publishes it."],
  },
  {
    id: "zero",
    q: "Count the hidden deaths as zero",
    verdict: "refused",
    tag: "refusal 255",
    headline: "A hidden count isn’t zero.",
    body: "Public files blank out small counts to protect privacy. The code keeps each blank as a range from 0 to 9 and carries that range into every total built on it.",
    next: ["Next", refusal(255).hint + "."],
  },
  {
    id: "funded",
    q: "Say the trust is fully funded",
    verdict: "refused",
    tag: "phrase registry",
    headline: "It says what was compared, and when.",
    body: "“Fully funded” is a conclusion for an actuary or an auditor. The software can report a balance against a formula.",
    list: { title: "What it writes in its place", items: [upper(fullyFunded.permitted.replace(/<id>/, "TX-2026").replace(/<date>/, "a named date"))] },
    next: ["Next", `The registry holds ${noClaims.length} such phrases, each with a replacement.`],
  },
  {
    id: "real",
    q: "Run a real funeral home",
    verdict: "refused",
    tag: "refusal 325",
    headline: "Real companies are closed to it.",
    body: `This is the program’s own reply: “${upper((golden("world_open").refusal as { what: string }).what)}.” M4 is the fourth milestone.`,
    next: ["Next", "List the simulated worlds and open one of those."],
  },
];

const H1 = "AI agents that can run a funeral company *but can’t sign for the dead*.";
const pace = Math.round(31_557_600 / census.totals.deaths[4]!);

const hero = `<section class="hero"><div class="hero-map" data-fig="lights"><canvas class="still" role="img" aria-label="Map of the United States drawn as ${grouped(countyCount)} points of light, one per county. Brighter lights mark counties where more residents died in the year to June 2025."></canvas><canvas class="moving" aria-hidden="true"></canvas><div class="tip" hidden></div></div>
<div class="wrap hero-grid"><div class="hero-copy"><p class="stage-line">In development. Simulation only. US and Canada.</p>
<h1 class="d1">${title(H1)}</h1>
<p class="lede">FrankenDeathcare is an open-source simulation of funeral homes, crematories and cemeteries, being built so that an AI agent can manage one. The agent plans crews, coolers, prices and capital. It has no way to perform ${actCount} kinds of act, such as releasing a person to cremation, and the Rust compiler enforces that today.</p>
<div class="cta"><a class="btn go" href="#ask">Put a request to the agent${icon("down")}</a><a class="btn" href="${repo}">Source on GitHub${icon("out")}</a></div></div>
<p class="hero-note">${grouped(countyCount)} counties, each as bright as the number of residents who died there in a year. Every ${pace} seconds, the average pace of deaths in the United States, one of them flares. <span>Census Bureau, year to June 2025</span></p></div></section>`;

const console_ = `<section class="ask" id="ask" aria-labelledby="ask-title"><div class="wrap"><div class="ask-panel" data-fig="ask">${embed("asks", asks)}<div class="ask-list"><h2 id="ask-title">Ask the agent to…</h2><p class="ask-note">The answers come from the project’s rules. No model is running here.</p><ul>${asks
  .map((a, i) => `<li><button type="button" data-pick="${a.id}" aria-pressed="${i === 0}" class="${a.verdict}">${escape(a.q)}</button></li>`)
  .join("")}</ul></div><div class="ask-out" data-out aria-live="polite">${askView(asks[0]!)}</div></div>
<dl class="figures">${[
  [String(actCount), "kinds of act that only a person can perform"],
  [String(interlockCount), "safety interlocks that nobody can override"],
  [String(refusalCount), "refusal codes, each with a next step"],
  [grouped(tests), "tests in the Rust workspace"],
]
  .map(([n, t]) => `<div><dt>${t}</dt><dd>${n}</dd></div>`)
  .join("")}</dl></div></section>`;

export const home = (urls: { refusals: string }) =>
  hero +
  console_ +
  company.render() +
  boundary.render() +
  custody.render() +
  evidence.render() +
  money.render() +
  atlas.render() +
  agents.render(urls.refusals) +
  progress.render();
