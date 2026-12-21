import { noClaims } from "../data";
import { initial as hiddenInitial, view as hiddenView } from "../figures/hidden";
import { view as meetView } from "../figures/meet";
import { examples, view as wordsView } from "../figures/phrases";
import { escape } from "../layout";
import { chapterClose, chapterOpen, embed, figure, section, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "evidence",
  number: "4",
  label: "Evidence",
  title: "A guess *stays marked as a guess*.",
  thesis:
    "Deathcare data is thin. Small counts are hidden to protect privacy, cemetery records are on paper, and operators don’t publish their costs. An agent that forgets which numbers were measured will be confident and wrong. Every number in the project carries its unit, its date, the kind of evidence behind it and what is still unknown.",
  sections: [
    ["combine", "Combining claims"],
    ["hidden", "Counts that are hidden"],
    ["words", "Words it won’t say"],
  ],
  blurb: "Every number carries its unit, date, evidence class and unknowns, and combining claims can’t make a weak one look strong.",
  card: { figure: "meet", headline: "A guess *stays marked as a guess*.", line: "Combine a measurement with a model’s output and the result is only as strong as the model." },
};

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "combine",
    layout: "split",
    title: "The weaker claim *sets the class*.",
    kicker: "Multiply a measured death count by an unscored model’s forecast and you have a forecast. The type system does this arithmetic on every claim, and no caller can set the answer.",
    body: figure({
      name: "meet",
      todo: "Pick two claims",
      kind: "live",
      source: "crates/fdcare-claim/src/lift/epistemic.rs",
      body: `<div data-out>${meetView("Measured", "ModelledUncalibrated")}</div>`,
    }),
  }) +
  section({
    id: "hidden",
    layout: "split",
    title: "Hidden doesn’t *mean zero*.",
    kicker: "Public death files leave out small counts so that nobody can be identified. Treating those blanks as zero makes rural counties look healthier than they are. The project keeps each one as a range and carries the range into the total.",
    body: figure({
      name: "hidden",
      todo: "Press a county to change it",
      kind: "live",
      source: "crates/fdcare-core/src/count.rs",
      note: "Invented counts. The hidden range of 0 to 9 is the one the project uses for CDC WONDER files.",
      body: `<div data-out>${hiddenView(hiddenInitial)}</div>`,
    }),
  }) +
  section({
    id: "words",
    layout: "split",
    title: `${noClaims.length} phrases *it won’t say*.`,
    kicker: "Words such as “adequate” and “audited” promise something software can’t know. The registry lists them with a replacement that says what was computed, from which rule, and who acted.",
    body: figure({
      name: "phrases",
      todo: "Type a sentence, or try one",
      kind: "live",
      source: "registries/no_claim_words.toml",
      note: "Dotted words are blanks the software fills with a record or a rule version.",
      body: `${embed("words", noClaims)}<label class="field"><span class="sr">A sentence to check</span><textarea rows="2" maxlength="280" spellcheck="false">${escape(examples[0]!)}</textarea></label><div class="tries">${["The trust", "The release", "The law", "The cooler"].map((t, i) => `<button type="button" class="chip" data-try="${i}">${t}</button>`).join("")}</div><div class="words-out" data-out aria-live="polite">${wordsView(examples[0]!, noClaims)}</div>`,
    }),
  }) +
  chapterClose;
