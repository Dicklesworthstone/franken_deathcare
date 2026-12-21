import { editionId, preneedEdition } from "../data";
import { initial, pack, view as preneedView } from "../figures/preneed";
import { fields, view as priceView } from "../figures/price";
import { first, local, view as waitView } from "../figures/wait";
import { escape, planUrl } from "../layout";
import { chapterClose, chapterOpen, embed, figure, icon, range, section, seg, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "money",
  number: "5",
  label: "Money",
  title: "Money taken now for *a funeral years away*.",
  thesis:
    "People pay for funerals in advance, and the industry’s largest operator says those contracts come due about ten years later on average. Someone has to hold that money, invest it and give it back when a buyer changes their mind. The rules are written per state, with their own caps, floors and deadlines, so FrankenDeathcare computes them from dated rule files.",
  sections: [
    ["preneed", "Canceling a prepaid funeral"],
    ["waiting", "A wait across a clock change"],
    ["prices", "Prices without a caller"],
  ],
  blurb: "Preneed trust deposits, refunds, waiting periods and price lists, computed from dated rule files in whole cents.",
  card: { figure: "preneed", crop: ".ledger-flow", headline: "Money taken now for *a funeral years away*.", line: "What the seller keeps, what goes to trust, and what a family gets back on canceling." },
};

const statute = "https://tcss.legis.texas.gov/resources/FI/htm/FI.154.htm";

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "preneed",
    title: "What comes back when *a buyer cancels*?",
    kicker: "The seller can keep part of each payment up to a cap. The rest goes to trust. In the first year the refund has a floor, and when the trust holds less than the floor, the seller pays the difference.",
    body: figure({
      name: "preneed",
      todo: "Change the contract",
      kind: "live",
      source: `registries/editions/US-TX/preneed/tx-preneed-2026-synth.toml`,
      sourceLabel: editionId,
      note: `Modeled on [Texas Finance Code chapter 154](${statute}). No second reader has checked this rule file, so the project labels it Synthetic. Don’t use it for a real contract. The arithmetic on this page reproduces the file’s three known answers.`,
      body: `${embed("edition", pack(preneedEdition))}<div class="preneed"><div class="controls stack">${range("price", "Contract price", 2000, 20000, 500, initial.price, "$10,000")}${seg("plan", "Payments so far", [["parts", "Three installments"], ["full", "Paid in full"]], initial.plan)}${range("earnings", "Trust earnings so far", 0, 3000, 50, initial.earnings, "$0")}${seg("cancel", "Who cancels, and when", [["first-year", "Buyer, first year"], ["later", "Buyer, later"], ["seller", "At the seller’s request"]], initial.cancel)}</div><div data-out aria-live="polite">${preneedView(initial, preneedEdition)}</div></div>`,
    }),
  }) +
  section({
    id: "waiting",
    layout: "split",
    title: "48 hours that *end after 47*.",
    kicker: "Texas asks for 48 hours between death and cremation unless an official waives them. On the weekend the clocks go forward, “the same time two days later” comes an hour early. The rule file doesn’t say which reading it means, so the later one applies.",
    body: figure({
      name: "wait",
      todo: "Choose a night, or set your own",
      kind: "live",
      source: "registries/editions/US-TX/waiting/tx-waiting-2026-synth.toml",
      sourceLabel: "US-TX-WAITING-2026-SYNTH",
      note: "Texas Central time. This rule file is also marked Synthetic.",
      body: `<div class="controls">${seg("start", "Night of the death", [["spring", "Clocks go forward"], ["plain", "No change"], ["autumn", "Clocks go back"]], "spring")}<label class="when"><span>Time of death</span><input type="datetime-local" min="2007-01-01T00:00" max="2060-12-31T23:59" value="${local(first)}"></label></div><div data-out aria-live="polite">${waitView(first)}</div>`,
    }),
  }) +
  section({
    id: "prices",
    layout: "split",
    title: "The price can’t know *who is asking*.",
    kicker: "Grieving families are easy to overcharge. In this design a price depends on the location, the item and the date. An agent can propose a new list, and a person publishes it for everyone.",
    more: ["Pricing decisions, section 17 of the plan", planUrl],
    body: figure({
      name: "price",
      todo: "Try to add a field",
      kind: "design",
      source: "COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md",
      sourceLabel: "ADR-PRICE-03",
      body: `<div class="price"><div class="price-form"><p>What a price depends on</p><ul><li>${icon("check")}Location</li><li>${icon("check")}Item</li><li>${icon("check")}Effective date</li></ul></div><div class="price-try"><p>Try adding</p><ul>${Object.entries(fields)
        .map(([id, [name]], i) => `<li><button type="button" class="chip" data-pick="${id}" aria-pressed="${i === 0}">${escape(name)}</button></li>`)
        .join("")}</ul></div><div class="price-out" data-out aria-live="polite">${priceView("family")}</div></div>`,
    }),
  }) +
  chapterClose;
