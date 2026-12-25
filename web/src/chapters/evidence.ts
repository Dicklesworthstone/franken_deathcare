import { noClaims } from "../data";
import { initial as hiddenInitial, view as hiddenView } from "../figures/hidden";
import { coverage, percent, reportDay, request, score, SCORE_FROM, SLIDER_FROM, startReport, view as castView, type Answer, type Reports } from "../figures/nowcast";
import { examples, request as wordsRequest, view as wordsView, type Answer as Words } from "../figures/phrases";
import { ask } from "../kernel";
import { escape } from "../layout";
import { chapterClose, chapterOpen, duo, embed, figure, icon, range, section, type Chapter } from "../parts";
import deaths from "../../data/deaths.json";

export const reports: Reports = deaths.reports;
/** The built page and the browser both run the packaged model over this same archive. */
export const cast = score(reports, ask);
const dates = coverage(reports);
const start = startReport(reports);
const summary = cast.n
  ? `Across ${cast.n} matched weeks, the first count missed by ${percent(cast.reported)} on average. The model missed by ${percent(cast.estimated)} and carrying forward an older count missed by ${percent(cast.carried)}.`
  : "There are no weeks with all three estimates and a positive settled count.";
const choice = "We chose the six-week lag after trying several lags on this archive.";

export const chapter: Chapter = {
  id: "evidence",
  number: "05",
  label: "Evidence",
  title: "How close was *the first count*?",
  thesis: `Death certificates arrive over time. Replay the CDC’s weekly US death counts and compare two ways to estimate the total. ${summary} ${choice}`,
  facts: [
    [percent(cast.reported), "first report · mean absolute percentage error"],
    [percent(cast.estimated), "model · mean absolute percentage error"],
    [percent(cast.carried), "six-week carry · mean absolute percentage error"],
    [String(cast.n), "weeks shared by all three comparisons"],
  ],
  sections: [
    ["nowcast", "Replay weekly death counts"],
    ["hidden", "Hidden counts"],
    ["words", "Check a sample sentence"],
  ],
  blurb: `Historical replay of US death counts. ${summary} ${choice}`,
  alt: `A van driving through a small town at night beside a chart of archived weekly US deaths. ${summary} ${choice}`,
};

function methods() {
  const { excluded: e, slider } = cast;
  return `<details class="cast-method"><summary>Which weeks count toward the score?</summary>
<p>The score starts at reporting cutoff ${SCORE_FROM}${cast.dates ? ` (${reportDay(reports, SCORE_FROM)})` : ""}. On each cutoff, we take the first report for the previous week. We compare it, the model and the six-week carry with the latest recorded count at least 26 weeks later. We average the absolute differences divided by that later count.</p>
<p>The model uses up to 52 weeks of history and reports at ages 1, 2, 3, 4, 6 and 12 weeks. The carry uses the most recent six-week count available in that same window. ${choice} This replay measures historical error only.</p>
<p>${cast.n} of ${cast.dates} cutoffs qualify. We exclude a week from all three scores at its first missing requirement. ${e.missing} lacked a first report, ${e.suppressed} had a suppressed first or later count, ${e.unsettled} lacked a settled outcome, ${e.zero} had a zero outcome, ${e.noControl} lacked a six-week count and ${e.noEstimate} lacked a model estimate. A zero outcome has no percentage error.</p>
<p>The slider starts at cutoff ${SLIDER_FROM}, after a full year of history. Its ${slider.dates} cutoffs include ${slider.matched} scored weeks. Each view shows 26 weeks, so a week can appear more than once. ${slider.missing} of ${slider.positions} positions have no report by that cutoff. ${slider.suppressed} are explicitly suppressed.</p></details>`;
}

const controls = reports.rows.length > SLIDER_FROM
  ? `<div class="controls line" inert><button type="button" class="play" data-play aria-pressed="false" aria-label="Play the historical weeks">${icon("play")}${icon("pause")}</button>${range("now", "Reporting week ending", SLIDER_FROM, reports.rows.length, 1, start, reportDay(reports, start))}</div>`
  : start ? `<p>Reporting week ending ${reportDay(reports, start)}</p>` : "";

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "nowcast",
    title: "Replay *the weekly reports*.",
    kicker: "Move the cutoff to see what the CDC had reported by each week. The solid bars show counts on file and the outlines show the model’s estimates. The white line shows later outcomes, which the model never sees.",
    body: figure({
      name: "nowcast",
      todo: "Historical replay",
      kind: "rust",
      source: "crates/fdcare-world/src/demand/revision.rs",
      note: `US deaths from CDC’s National Center for Health Statistics via [Delphi Epidata](https://cmu-delphi.github.io/delphi-epidata/). ${dates.weeks} weeks of deaths${dates.last ? ` from ${dates.first} through ${dates.last}` : ""}. ${dates.issues} distinct issue weeks${dates.lastIssue ? ` from ${dates.firstIssue} through ${dates.lastIssue} in the first 13 reporting lags` : ""}. Saturdays identify weeks. The archive supplies no exact publication times.`,
      body: `${embed("reports", reports)}${controls}<div data-out>${start ? castView(reports, start, ask<Answer>(request(reports, start)), cast) : "No national weeks on file."}</div>${methods()}`,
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
      title: `Check for ${noClaims.length} *listed phrases*.`,
      kicker: "The scanner marks words like “audited” and “adequate” and suggests how to describe the calculation instead. It checks wording in this tab. It cannot verify the facts, approve a message or send it.",
      body: figure({
        name: "phrases",
        todo: "Try an example or type a fictional sentence",
        kind: "rust",
        source: "registries/no_claim_words.toml",
        data: ` data-phrases="${noClaims.length}"`,
        body: `<div class="tries">${["The trust", "The release", "The law", "The cooler"].map((t, i) => `<button type="button" class="chip" data-try="${i}" disabled>${t}</button>`).join("")}</div><label class="field"><span class="sr">Sample sentence for a local wording check</span><textarea rows="2" maxlength="280" spellcheck="false" autocomplete="off" disabled>${escape(examples[0]!)}</textarea></label><div class="words-out" data-out aria-live="polite">${wordsView(examples[0]!, ask<Words>(wordsRequest(examples[0]!)), noClaims.length)}</div>`,
      }),
    }),
  ) +
  chapterClose;
