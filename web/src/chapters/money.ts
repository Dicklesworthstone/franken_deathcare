import { view as loweringView } from "../figures/lowering";
import { initial as flInitial, request as flRequest, view as flView, type Answer as Florida } from "../figures/trust";
import { initial, request, view as preneedView, type Answer } from "../figures/preneed";
import { request as waitRequest, START, view as waitView, type Answer as Wait } from "../figures/wait";
import { ask } from "../kernel";
import { editionId } from "../data";
import { dollars } from "../figures/lib";
import { chapterClose, chapterOpen, figure, range, section, seg, type Chapter } from "../parts";

const florida = ask<Florida>(flRequest(flInitial));
if (!florida.short) throw Error("The Florida example no longer shows a gap");
const refund = ask<Answer>(request(initial));
const texas = "https://tcss.legis.texas.gov/resources/FI/htm/FI.154.htm";
const usd = (dollars: number) => `$${dollars.toLocaleString("en-US")}`;

export const chapter: Chapter = {
  id: "money",
  number: "06",
  label: "Money",
  title: "Money taken now for *a funeral years away*.",
  thesis:
    "When a family pays in advance, how much goes into trust? What happens if the buyer cancels? Change a sample contract to see the Florida deposit calculation or a refund under a synthetic Texas rule. Each example runs separately in this tab.",
  facts: [
    [dollars(florida.perItem), "Florida example · deposit per contract"],
    [dollars(florida.short), "shortfall using the shortcut"],
    [dollars(refund.paid), "Texas example · paid so far"],
    [dollars(refund.refund), "first-year refund in that example"],
  ],
  sections: [
    ["florida", "Compare two deposit calculations"],
    ["preneed", "Canceling a prepaid funeral"],
    ["waiting", "A wait across a clock change"],
    ["lowering", "What the money was for"],
  ],
  blurb: "Compare deposit calculations, try a cancellation under a synthetic Texas rule and follow a simulated wait across a clock change.",
  alt: `A casket on a lowering device under oaks in December. A sample contract shows ${dollars(refund.paid)} in payments and a ${dollars(refund.refund)} refund.`,
};

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "florida",
    title: "When does a shortcut *leave a gap*?",
    kicker: "The Florida example takes the larger of 30% of the price and 110% of the cost for each item. Adding the items first can miss a shortfall when different floors apply. Try changing a cost until the two totals agree.",
    body: figure({
      name: "trust",
      todo: "Change the contract",
      kind: "rust",
      source: "crates/fdcare-world/src/ops/trade.rs",
      body: `<div class="controls grid five">${range("casket", "Casket, price", 500, 9000, 100, flInitial.casket, usd(flInitial.casket))}${range("casketCost", "Casket, cost", 100, 6000, 50, flInitial.casketCost, usd(flInitial.casketCost))}${range("marker", "Marker, price", 200, 4000, 50, flInitial.marker, usd(flInitial.marker))}${range("markerCost", "Marker, cost", 100, 3000, 50, flInitial.markerCost, usd(flInitial.markerCost))}${range("contracts", "Contracts like this", 10, 2000, 10, flInitial.contracts, String(flInitial.contracts))}</div><div data-out aria-live="polite">${flView(flInitial, florida)}</div>`,
    }),
  }) +
  section({
    id: "preneed",
    title: "What comes back when *a buyer cancels*?",
    kicker: "In this synthetic Texas example the seller holds back part of each payment, up to a cap, and deposits the rest in trust within 30 days. When the buyer cancels, only half the earnings go toward the refund. In the first year the seller covers any gap between that payout and 90% of payments.",
    body: figure({
      name: "preneed",
      todo: "Change the contract",
      kind: "rust",
      source: "crates/fdcare-law/src/kernel.rs",
      note: `Synthetic edition ${editionId}, modeled on [Texas Finance Code chapter 154](${texas}).`,
      body: `<div class="preneed"><div class="controls stack">${range("price", "Contract price", 2000, 20000, 500, initial.price, usd(initial.price))}${range("earnings", "Trust earnings so far", 0, 3000, 50, initial.earnings, usd(initial.earnings))}${seg("plan", "Payments so far", [["parts", "Three installments"], ["full", "Paid in full"]], initial.plan, true)}${seg("cancel", "Who cancels, and when", [["first-year", "Buyer, first year"], ["standard", "Buyer, later"], ["seller", "At the seller’s request"]], initial.cancel, true)}</div><div data-out aria-live="polite">${preneedView(initial, refund)}</div></div>`,
    }),
  }) +
  section({
    id: "waiting",
    title: "When does *a 48-hour wait* end?",
    kicker: "Across a clock change, the same local time two days later can arrive after 47 or 49 hours. This Central time example compares that reading with 48 elapsed hours and waits for the later one.",
    body: figure({
      name: "wait",
      todo: "Choose a night, or set your own",
      kind: "rust",
      source: "crates/fdcare-core/src/time.rs",
      body: `<div class="controls line">${seg("start", "Night of the death", [["spring", "Clocks go forward"], ["plain", "No change"], ["autumn", "Clocks go back"]], "spring")}<label class="when"><span>Time of death, Central</span><input type="datetime-local" min="2007-01-01T00:00" max="2060-12-31T23:59" value="${START}"></label></div><div data-out aria-live="polite">${waitView(ask<Wait>(waitRequest(START)!))}</div>`,
    }),
  }) +
  section({
    id: "lowering",
    title: "Years later, *at the graveside*.",
    kicker: "A lowering device has no motor. The casket’s own weight turns the rollers, a gear train spins a small governor 45 times as fast, and its shoes swing out against a drum until the descent is steady. Let the brake off and watch the governor find its speed.",
    body: figure({
      name: "lowering",
      todo: "Ease the brake off",
      kind: "rust",
      source: "web/works/src/lowering.rs",
      note: "Rollers, straps, gears, governor and brake are worked out by [FrankenSim](https://frankensim.org/) as you move the lever. The trees move in its wind.",
      body: loweringView(),
    }),
  }) +
  chapterClose;
