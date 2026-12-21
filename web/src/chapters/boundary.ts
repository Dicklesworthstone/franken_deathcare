import { actCount, acts, convert, forges, groups, interlockCount } from "../data";
import { view as actView, type ActView } from "../figures/acts";
import { view as forgeView, type Attempt } from "../figures/forge";
import { escape } from "../layout";
import { chapterClose, chapterOpen, embed, figure, icon, section, type Chapter } from "../parts";
import { actText, basisText, lockText, packetFor } from "../words";

export const chapter: Chapter = {
  id: "boundary",
  number: "2",
  label: "Boundary",
  title: "The agent *can’t sign*.",
  thesis: `Releasing someone to cremation can’t be taken back. It is one of ${actCount} acts that FrankenDeathcare keeps for people. The type that records a human act has no public constructor, and the list of things an agent may do has no entry for any of them. The agent gathers the evidence, and a person decides.`,
  sections: [
    ["acts", `The ${actCount} acts`],
    ["forge", "Try to forge one"],
  ],
  blurb: `${actCount} acts, from accepting a case to releasing cremated remains, wait for a person. The Rust compiler rejects code that tries to give one to an agent.`,
  card: { figure: "acts", headline: "The agent *can’t sign*.", line: `${actCount} acts wait for a person. Each one lists its packet, its signer and what can still block it.` },
};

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

const [literal, reserved, phase, kind] = forges;
const attempts: Attempt[] = [
  { id: "convert", name: "Turn the agent’s action into a signature", ...convert(FIRST), says: `Nothing converts an agent’s effect into a human act. A macro writes this test once for each of the ${actCount} acts.` },
  { id: "literal", name: "Fill in the record by hand", ...literal!, says: "The seal is a private field. Code outside the crate can’t write it, even when copying a real act." },
  { id: "class", name: "Ask for a “reserved” permission", ...reserved!, says: "The agent’s list of action classes has no such entry, so there is nothing to grant by mistake." },
  { id: "phase", name: "Pass off permission as the deed", ...phase!, says: "Having permission and having done it are different types. A record of the first can’t stand in for the second." },
  { id: "swap", name: "Reuse a signature from another act", ...kind!, says: "A controller’s approval of a ledger posting can’t release a person to cremation." },
];

export const render = () => {
  const permanent = acts.filter((a) => a.irreversible).length;
  return (
    chapterOpen(chapter) +
    section({
      id: "acts",
      title: `*${actCount} acts* wait for a person.`,
      kicker: `${permanent} of them can’t be undone. On top of the signature, ${interlockCount} interlocks can hold an act back, and nobody can override those.`,
      body: figure({
        name: "acts",
        todo: "Pick an act",
        kind: "registry",
        source: "registries/reserved_acts.toml",
        note: "“Licensed” means whatever license the place requires. The packet items are the registry’s, in plainer words.",
        body: `${embed("acts", actViews)}<div class="acts"><div class="act-list">${groups
          .map(
            (g, i) => `<div role="group" aria-label="${g}"><p>${g}</p><ul>${actViews
              .filter((_, k) => acts[k]!.group === i)
              .map((a) => `<li><button type="button" data-pick="${a.id}" aria-pressed="${a.id === FIRST}"${a.irreversible ? ' class="irr"' : ""}>${icon("flame")}${escape(a.name)}</button></li>`)
              .join("")}</ul></div>`,
          )
          .join("")}<p class="act-key">${icon("flame")}A filled flame marks an act that can’t be undone.</p></div><div class="act-out" data-out aria-live="polite">${actView(actViews.find((a) => a.id === FIRST)!)}</div></div>`,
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
    chapterClose
  );
};
