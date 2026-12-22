import { view as hoistView } from "../figures/hoist";
import { act, actCount, acts, convert, forges, groups, interlockCount, interlocks } from "../data";
import { view as actView, type ActView } from "../figures/acts";
import { view as forgeView, type Attempt } from "../figures/forge";
import { view as lockView, type Lock } from "../figures/locks";
import { escape } from "../layout";
import { chapterClose, chapterOpen, embed, figure, icon, section, type Chapter } from "../parts";
import { actText, basisText, lockText, packetFor } from "../words";

const permanent = acts.filter((a) => a.irreversible).length;
export const chapter: Chapter = {
  id: "boundary",
  number: "03",
  label: "Boundary",
  title: "The agent *can’t sign*.",
  thesis: `Releasing someone to cremation can’t be taken back. It is one of ${actCount} acts that FrankenDeathcare keeps for people. The agent gathers the evidence, a person decides, and agent code that tries to skip that step doesn’t compile.`,
  facts: [
    [String(actCount), "acts kept for people"],
    [String(permanent), "of them can’t be undone"],
    [String(interlockCount), "interlocks with no override"],
    ["0", "ways for agent code to build a signature"],
  ],
  sections: [
    ["forge", "Forge a signature"],
    ["acts", `The ${actCount} acts`],
    ["hoist", "A door that waits for a name"],
    ["locks", "The interlocks"],
  ],
  blurb: `${actCount} acts, from accepting a case to releasing cremated remains, wait for a person. The Rust compiler rejects code that tries to give one to an agent.`,
  alt: "The door of a cremation chamber rising on its chains with the firebrick glowing behind it, beside the words: The agent can’t sign. 41 flames below stand for the acts that wait for a person; 11 are filled because they can’t be undone.",
};

/* ---------- Acts and interlocks ---------- */
const upper = (s: string) => s[0]!.toUpperCase() + s.slice(1);
const lower = (s: string) => s[0]!.toLowerCase() + s.slice(1);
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
    id: "forge",
    title: "Try to *forge a signature*.",
    kicker: "Most agent safety is a policy checked while the program runs. Here a human act is its own Rust type, and only the signing path can make one. Five forgeries live in the repository as tests, and each passes only while the compiler rejects it.",
    body: figure({
      name: "forge",
      todo: "Choose a forgery",
      kind: "registry",
      source: "crates/fdcare-core/src/acts.rs",
      body: `${embed("attempts", attempts)}<div class="forge"><ul class="picks">${attempts
        .map((a, i) => `<li><button type="button" data-pick="${a.id}" aria-pressed="${i === 0}">${escape(a.name)}</button></li>`)
        .join("")}</ul><div class="forge-out" data-out aria-live="polite">${forgeView(attempts[0]!)}</div></div>`,
    }),
  }) +
  section({
    id: "acts",
    title: `*${actCount} acts* wait for a person.`,
    kicker: "A filled flame can’t be undone. Pick any act to see what the agent has to put in the packet, who signs, and what still gets checked after they do.",
    body: figure({
      name: "acts",
      todo: "Pick an act",
      kind: "registry",
      source: "registries/reserved_acts.toml",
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
    id: "hoist",
    title: "310 kilos of door, and *nobody has signed*.",
    kicker: "This is the door of a cremation chamber. A brake motor turns a 90 to 1 gear train, and two roller chains lift the steel and firebrick against a counterweight. Ask for the door and the hoist refuses. Sign, and the bolt draws, the brake lets go and the load goes onto the teeth.",
    body: figure({
      name: "hoist",
      todo: "Ask for the door, then sign for it",
      kind: "rust",
      source: "web/works/src/hoist.rs",
      note: "The mechanics are [FrankenSim](https://frankensim.org/), compiled for this page: involute gear teeth, a spring-set brake, chain and counterweight, and heat moving through the door. The drawing only puts each part where the engine says it is.",
      body: hoistView(),
    }),
  }) +
  section({
    id: "locks",
    title: `${upper(words[onRelease]!)} locks on *one release*.`,
    kicker: `A signature isn’t enough while an interlock holds. ${upper(words[onRelease]!)} of the ${words[interlockCount]} can stop a release to cremation, and nobody can override one: the agent, the director or the owner.`,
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
  chapterClose;
