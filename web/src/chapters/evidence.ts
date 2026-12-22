import { noClaims } from "../data";
import { initial as hiddenInitial, view as hiddenView } from "../figures/hidden";
import { reportDay, request, score, START, view as castView, type Answer, type Reports } from "../figures/nowcast";
import { examples, request as wordsRequest, view as wordsView, type Answer as Words } from "../figures/phrases";
import { ask } from "../kernel";
import { escape } from "../layout";
import { chapterClose, chapterOpen, duo, embed, figure, icon, range, section, type Chapter } from "../parts";
import deaths from "../../data/deaths.json";

export const reports: Reports = deaths.reports;
/** How the kernel did on every date the record allows, computed while the site is built and again in the reader's browser. */
export const cast = score(reports, ask);
const pct = (p: number) => `${Math.round(p * 100)}%`;
if (!(cast.estimated * 5 < cast.reported)) throw Error("The nowcast no longer beats the first report the way the page says");

export const chapter: Chapter = {
  id: "evidence",
  number: "05",
  label: "Evidence",
  title: "Know the count *before it’s in*.",
  thesis: `The CDC’s first count for a week is missing most of that week’s deaths, because certificates take time to arrive. The kernel learns how past weeks filled in and estimates the rest the same day. Over ${cast.n} weekly reports, that cut the average miss from ${pct(cast.reported)} to ${pct(cast.estimated)}.`,
  facts: [
    [pct(cast.reported), "average miss in the first published count"],
    [pct(cast.estimated), "average miss after the kernel’s estimate"],
    ["0 to 9", "what a hidden count stands for"],
    [String(noClaims.length), "phrases the software won’t say"],
  ],
  sections: [
    ["nowcast", "See this week’s deaths early"],
    ["hidden", "Hidden counts"],
    ["words", "Words it won’t say"],
  ],
  blurb: `A kernel that estimates this week’s deaths from the CDC’s partial first count. Its average miss over ${cast.n} real reports is ${pct(cast.estimated)}.`,
  alt: "A van driving through a small town at night, beside the words: Know the count before it’s in. A chart of weekly deaths shows the average miss falling from 61% to 7%.",
};

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "nowcast",
    title: "The CDC’s own reports, *finished early*.",
    kicker: "Real weekly counts of US deaths, as they stood on each report date. Drag through time: the solid bar is what had been published, the outline is what the kernel made of it that day, and the line is where the count ended up.",
    body: figure({
      name: "nowcast",
      todo: "Drag the report date, or press play",
      kind: "rust",
      source: "crates/fdcare-world/src/demand/revision.rs",
      note: `Death counts from [CDC’s National Center for Health Statistics](https://data.cdc.gov/d/r8kw-7aab), with past reports from [Delphi Epidata](https://cmu-delphi.github.io/delphi-epidata/) at Carnegie Mellon. Each estimate uses only what was public on its date.`,
      body: `${embed("reports", reports)}<div class="controls line"><button type="button" class="play" data-play aria-pressed="false" aria-label="Play the reports">${icon("play")}${icon("pause")}</button>${range("now", "Report of", 52, reports.rows.length, 1, START, reportDay(reports, START))}</div><div data-out>${castView(reports, START, ask<Answer>(request(reports, START)), cast)}</div>`,
    }),
  }) +
  duo(
    section({
      id: "hidden",
      layout: "half",
      title: "Hidden doesn’t *mean zero*.",
      kicker: "Public files blank out small counts for privacy. Read those blanks as zero and rural counties look healthier than they are. Here a blank stays a range, all the way into the total.",
      body: figure({
        name: "hidden",
        todo: "Press a county to change it",
        kind: "live",
        source: "crates/fdcare-core/src/count.rs",
        body: `<div data-out>${hiddenView(hiddenInitial)}</div>`,
      }),
    }),
    section({
      id: "words",
      layout: "half",
      title: `${noClaims.length} phrases *it won’t say*.`,
      kicker: "“Audited” and “adequate” are promises software can’t keep. The scanner catches them and offers a sentence that says what was computed, from which rule, and who acted.",
      body: figure({
        name: "phrases",
        todo: "Type a sentence, or try one",
        kind: "rust",
        source: "registries/no_claim_words.toml",
        data: ` data-phrases="${noClaims.length}"`,
        body: `<div class="tries">${["The trust", "The release", "The law", "The cooler"].map((t, i) => `<button type="button" class="chip" data-try="${i}">${t}</button>`).join("")}</div><label class="field"><span class="sr">A sentence to check</span><textarea rows="2" maxlength="280" spellcheck="false">${escape(examples[0]!)}</textarea></label><div class="words-out" data-out aria-live="polite">${wordsView(examples[0]!, ask<Words>(wordsRequest(examples[0]!)), noClaims.length)}</div>`,
      }),
    }),
  ) +
  chapterClose;
