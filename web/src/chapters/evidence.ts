import { noClaims } from "../data";
import { initial as hiddenInitial, view as hiddenView } from "../figures/hidden";
import { view as meetView } from "../figures/meet";
import { examples, view as wordsView } from "../figures/phrases";
import { escape } from "../layout";
import { classes } from "../model/evidence";
import { chapterClose, chapterOpen, embed, figure, section, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "evidence",
  number: "04",
  label: "Evidence",
  title: "A guess *stays marked as a guess*.",
  thesis:
    "Deathcare data is thin. Small counts are hidden, cemetery records are on paper, and operators don’t publish their costs. So every number here carries its unit, its date, the kind of evidence behind it and what is still unknown.",
  facts: [
    [String(classes.length), "classes of evidence"],
    ["0 to 9", "what a hidden count stands for"],
    [String(noClaims.length), "phrases the software won’t say"],
  ],
  sections: [
    ["combine", "Combining claims"],
    ["hidden", "Hidden counts"],
    ["words", "Words it won’t say"],
  ],
  blurb: "Every number carries its unit, date, evidence class and unknowns, and combining claims can’t make a weak one look strong.",
  alt: "A town at night with a few windows lit, beside the words: A guess stays marked as a guess.",
};

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "combine",
    layout: "split",
    title: "The weaker claim *sets the class*.",
    kicker: "Multiply a measured death count by an unscored model’s forecast and you have a forecast. The type system does this for every claim, and no caller can set the answer.",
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
    layout: "flip",
    title: "Hidden doesn’t *mean zero*.",
    kicker: "Public death files leave out small counts so that nobody can be identified. Reading those blanks as zero makes rural counties look healthier than they are.",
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
    kicker: "“Adequate” and “audited” promise something software can’t know. The registry pairs each phrase with a replacement that says what was computed, from which rule, and who acted.",
    body: figure({
      name: "phrases",
      todo: "Type a sentence, or try one",
      kind: "live",
      source: "registries/no_claim_words.toml",
      note: "Dotted words are blanks the software fills with a record or a rule version.",
      body: `${embed("words", noClaims)}<div class="tries">${["The trust", "The release", "The law", "The cooler"].map((t, i) => `<button type="button" class="chip" data-try="${i}">${t}</button>`).join("")}</div><label class="field"><span class="sr">A sentence to check</span><textarea rows="2" maxlength="280" spellcheck="false">${escape(examples[0]!)}</textarea></label><div class="words-out" data-out aria-live="polite">${wordsView(examples[0]!, noClaims)}</div>`,
    }),
  }) +
  chapterClose;
