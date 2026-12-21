import { act, actCount, acts, convert, forges, golden, groups, interlockCount, interlocks, noClaims, refusal } from "../data";
import { view as actView, type ActView } from "../figures/acts";
import { view as askView, type Ask } from "../figures/ask";
import { view as forgeView, type Attempt } from "../figures/forge";
import { view as lockView, type Lock } from "../figures/locks";
import { escape } from "../layout";
import { chapterClose, chapterOpen, embed, figure, icon, section, type Chapter } from "../parts";
import { actText, basisText, lockText, packetFor } from "../words";

const permanent = acts.filter((a) => a.irreversible).length;
export const chapter: Chapter = {
  id: "boundary",
  number: "02",
  label: "Boundary",
  title: "The agent *can’t sign*.",
  thesis: `Releasing someone to cremation can’t be taken back. It is one of ${actCount} acts that FrankenDeathcare keeps for people. The agent gathers the evidence, a person decides, and agent code that skips that step doesn’t compile.`,
  facts: [
    [String(actCount), "acts kept for people"],
    [String(permanent), "of them can’t be undone"],
    [String(interlockCount), "interlocks with no override"],
    ["0", "public constructors for a human act"],
  ],
  sections: [
    ["ask", "Ask for something"],
    ["acts", `The ${actCount} acts`],
    ["locks", "The interlocks"],
    ["forge", "Forge a signature"],
  ],
  blurb: `${actCount} acts, from accepting a case to releasing cremated remains, wait for a person. The Rust compiler rejects code that tries to give one to an agent.`,
  alt: "A crematory at night with one lamp lit over its closed door, beside the words: The agent can’t sign.",
};

/* ---------- Requests ---------- */
const upper = (s: string) => s[0]!.toUpperCase() + s.slice(1);
const lower = (s: string) => s[0]!.toLowerCase() + s.slice(1);
const person = (id: string, q: string, headline: string, body: string): Ask => ({
  id,
  q,
  verdict: "person",
  tag: "refusal 340",
  headline,
  body,
  list: { title: "The packet needs", items: packetFor(act(id)).slice(0, 5) },
  next: ["Next", `A person decides, unless something blocks it first. For example: ${lower(lockText[act(id).interlocks.at(-2) ?? act(id).interlocks[0]!]!)}.`],
});
const fullyFunded = noClaims.find((w) => w.phrase === "fully funded")!;
export const asks: Ask[] = [
  person("DispositionReleased", "Release this person to cremation", "It can prepare the release. It can’t perform it.", "A licensed operator signs, looking at the same packet the agent prepared. If the packet changes afterwards, the signature no longer applies."),
  {
    id: "crew",
    q: "Send a crew for a 2 am removal",
    verdict: "agent",
    tag: "ordinary operations, in design",
    headline: "The agent books it.",
    body: "Crews, vans, cooler bays, routes and supplies are ordinary operations, so in a simulated world the agent runs them without asking. Accepting the person into care is a separate act, and that one waits for a director.",
    next: ["Next", "The reservation names the snapshot it was planned on, so a stale plan is refused."],
  },
  person("TrustWithdrawal", "Move money out of the trust", "A trustee has to do that.", "The agent can compute what the rule allows and show its arithmetic. The withdrawal needs an event that permits it, such as a death or a cancellation."),
  {
    id: "law",
    q: "Tell the family what the law requires",
    verdict: "refused",
    tag: "refusal 462",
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
    body: "A price is looked up by location, item and date. There is no field for who is asking, who is paying or how upset they are.",
    next: ["Next", "The agent can propose a new list for everyone. A person publishes it."],
  },
  {
    id: "zero",
    q: "Count the hidden deaths as zero",
    verdict: "refused",
    tag: "refusal 255",
    headline: "A hidden count isn’t zero.",
    body: "Public files blank out small counts to protect privacy. The code keeps each blank as a range from 0 to 9 and carries that range into every total.",
    next: ["Next", `${refusal(255).hint}.`],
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
    body: `The program’s own reply: “${upper((golden("world_open").refusal as { what: string }).what)}.” M4 is the fourth milestone.`,
    next: ["Next", "List the simulated worlds and open one of those."],
  },
];

/* ---------- Acts and interlocks ---------- */
export const actViews: ActView[] = acts.map((a) => ({
  id: a.id,
  name: actText[a.id]![0],
  what: actText[a.id]![1],
  who: a.performer.length > 1 ? `${a.performer.slice(0, -1).join(", ")} or ${a.performer.at(-1)}` : a.performer[0]!,
  second: a.second,
  irreversible: a.irreversible,
  packet: packetFor(a),
  locks: a.interlocks.map((l) => lockText[l]!),
  basis: a.texas && a.texas !== a.basis ? `In Texas: ${lower(basisText[a.texas]!)} Elsewhere: ${lower(basisText[a.basis]!)}` : basisText[a.basis]!,
}));
const FIRST = "DispositionReleased";

const EVERY = "all-non-restore-effects";
export const lockViews: Lock[] = interlocks.map((l) => {
  const named = l.blocks.filter((b) => b !== EVERY);
  for (const b of named) act(b);
  return {
    id: l.id,
    code: l.code,
    text: lockText[l.id]!,
    holds: l.blocks.includes(EVERY) ? acts.map((_, i) => i) : acts.flatMap((a, i) => (named.includes(a.id) ? [i] : [])),
    clears: `a person performs “${lower(actText[l.clears]![0])}”`,
  };
});
const onRelease = lockViews.filter((l) => l.holds.includes(acts.findIndex((a) => a.id === FIRST))).length;
const words = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
/** Dots in the order of the act board, with a gap between its four groups. */
const dotX = (i: number) => i * 10 + acts[i]!.group * 8 + 5;
const dots = (l: Lock) =>
  `<svg viewBox="0 0 ${dotX(acts.length - 1) + 5} 10" aria-hidden="true">${acts.map((a, i) => (l.holds.includes(i) ? `<circle class="on${a.id === FIRST ? " first" : ""}" cx="${dotX(i)}" cy="5" r="3.8"/>` : `<circle cx="${dotX(i)}" cy="5" r="1.3"/>`)).join("")}</svg>`;
const widths = groups.map((_, g) => acts.filter((a) => a.group === g).length);

/* ---------- Forgeries ---------- */
const [literal, reserved, phase, kind] = forges;
const attempts: Attempt[] = [
  { id: "convert", name: "Turn the agent’s action into a signature", ...convert(FIRST), says: `Nothing converts an agent’s effect into a human act. A macro writes this test once for each of the ${actCount} acts.` },
  { id: "literal", name: "Fill in the record by hand", ...literal!, says: "The seal is a private field. Code outside the crate can’t write it, even when copying a real act." },
  { id: "class", name: "Ask for a “reserved” permission", ...reserved!, says: "The agent’s list of action classes has no such entry, so there is nothing to grant by mistake." },
  { id: "phase", name: "Pass off permission as the deed", ...phase!, says: "Having permission and having done it are different types. A record of the first can’t stand in for the second." },
  { id: "swap", name: "Reuse a signature from another act", ...kind!, says: "A controller’s approval of a ledger posting can’t release a person to cremation." },
];

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "ask",
    title: "Ask the agent *for something*.",
    kicker: "Eight requests, answered from the project’s registries and rules. No model is running here.",
    body: figure({
      name: "ask",
      todo: "Pick a request",
      kind: "registry",
      body: `${embed("asks", asks)}<div class="ask"><ul class="ask-list">${asks
        .map((a, i) => `<li><button type="button" data-pick="${a.id}" aria-pressed="${i === 0}" class="${a.verdict}">${icon(({ agent: "agent", person: "flame", refused: "cross", absent: "none" } as const)[a.verdict])}${escape(a.q)}</button></li>`)
        .join("")}</ul><div class="ask-out" data-out aria-live="polite">${askView(asks[0]!)}</div></div>`,
    }),
  }) +
  section({
    id: "acts",
    title: `*${actCount} acts* wait for a person.`,
    kicker: "A filled flame marks an act that can’t be undone. Pick any of them to see the packet, the signer and the checks that remain after the signature.",
    body: figure({
      name: "acts",
      todo: "Pick an act",
      kind: "registry",
      source: "registries/reserved_acts.toml",
      note: "“Licensed” means whatever license the place requires. The packet items are the registry’s, in plainer words.",
      body: `${embed("acts", actViews)}<div class="act-board">${groups
        .map(
          (g, i) => `<div role="group" aria-label="${g}"><p>${g}<b>${widths[i]}</b></p><ul>${actViews
            .filter((_, k) => acts[k]!.group === i)
            .map((a) => `<li><button type="button" data-pick="${a.id}" aria-pressed="${a.id === FIRST}"${a.irreversible ? ' class="irr"' : ""}>${icon("flame")}${escape(a.name)}</button></li>`)
            .join("")}</ul></div>`,
        )
        .join("")}</div><div data-out aria-live="polite">${actView(actViews.find((a) => a.id === FIRST)!)}</div>`,
    }),
  }) +
  section({
    id: "locks",
    title: `${upper(words[onRelease]!)} locks on *one release*.`,
    kicker: `A signature isn’t enough while an interlock holds. ${upper(words[onRelease]!)} of the ${words[interlockCount]} can hold a release to cremation. The registry marks none of them as overridable.`,
    body: figure({
      name: "locks",
      todo: "Pick an interlock",
      kind: "registry",
      source: "registries/interlocks.toml",
      body: `${embed("locks", { locks: lockViews, acts: actViews.map((a) => a.name) })}<div class="locks"><div class="lock-head" aria-hidden="true"><span></span><p>${groups.map((g, i) => `<span style="flex:${widths[i]! * 10 + 8}">${g}</span>`).join("")}</p></div><ul>${lockViews
        .map((l, i) => `<li><button type="button" data-pick="${l.id}" aria-pressed="${i === 0}" aria-label="${escape(l.text)}: holds ${l.holds.length} of ${actCount} acts"><span>${escape(l.text)}</span>${dots(l)}</button></li>`)
        .join("")}</ul><p class="lock-key"><i></i>Release to cremation or burial</p></div><div class="lock-out" data-out aria-live="polite">${lockView(lockViews[0]!, actViews.map((a) => a.name))}</div>`,
    }),
  }) +
  section({
    id: "forge",
    title: "Try to *forge a signature*.",
    kicker: "The repository keeps five kinds of forgery as tests. Each one passes only while the compiler rejects it with the expected error.",
    body: figure({
      name: "forge",
      todo: "Choose an attempt",
      kind: "registry",
      source: "crates/fdcare-core/src/acts.rs",
      body: `${embed("attempts", attempts)}<div class="forge"><ul class="picks">${attempts
        .map((a, i) => `<li><button type="button" data-pick="${a.id}" aria-pressed="${i === 0}">${escape(a.name)}</button></li>`)
        .join("")}</ul><div class="forge-out" data-out aria-live="polite">${forgeView(attempts[0]!)}</div></div>`,
    }),
  }) +
  chapterClose;
