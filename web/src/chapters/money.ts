import { view as loweringView } from "../figures/lowering";
import { initial as flInitial, request as flRequest, view as flView, type Answer as Florida } from "../figures/trust";
import { initial, request, view as preneedView, type Answer } from "../figures/preneed";
import { request as waitRequest, START, view as waitView, type Answer as Wait } from "../figures/wait";
import { ask } from "../kernel";
import { chapterClose, chapterOpen, figure, range, section, seg, type Chapter } from "../parts";

const florida = ask<Florida>(flRequest(flInitial));
if (!florida.short) throw Error("The Florida example no longer shows a gap");
const texas = "https://tcss.legis.texas.gov/resources/FI/htm/FI.154.htm";
const usd = (dollars: number) => `$${dollars.toLocaleString("en-US")}`;

export const chapter: Chapter = {
  id: "money",
  number: "06",
  label: "Money",
  title: "Money taken now for *a funeral years away*.",
  thesis:
    "Families prepay for funerals. Somebody has to hold that money, invest it and give it back when a buyer changes their mind, and every state writes its own caps, floors and deadlines. FrankenDeathcare reads them from dated rule files and works in whole cents, so an auditor can rerun any answer.",
  facts: [
    ["10 years", "average wait before a prepaid funeral, says the largest operator"],
    ["30 days", "to deposit a payment in Texas"],
    ["90%", "refund floor in the first year"],
    ["0", "floating-point numbers in the rule kernel"],
  ],
  sections: [
    ["florida", "The shortcut that underfunds"],
    ["preneed", "Canceling a prepaid funeral"],
    ["waiting", "A wait across a clock change"],
    ["lowering", "What the money was for"],
  ],
  blurb: "Preneed trust deposits, refunds and waiting periods, computed in whole cents from dated rule files and checkable by digest.",
  alt: "A casket on a lowering device over a grave, under oaks in December, beside the words: Money taken now for a funeral years away. A diagram follows $2,000 in payments to a $1,800 refund.",
};

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "florida",
    title: "The spreadsheet shortcut that *underfunds a trust*.",
    kicker: "Florida’s trust rule sets a floor for each item: 30% of its price or 110% of its cost, whichever is larger. Add the items up first and the total looks right. The trust comes up short on every contract.",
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
    kicker: "In Texas the seller keeps part of each payment, up to a cap, and the rest goes to trust. When the trust holds less than the first-year floor, the seller makes up the difference.",
    body: figure({
      name: "preneed",
      todo: "Change the contract",
      kind: "rust",
      source: "crates/fdcare-law/src/kernel.rs",
      note: `Modeled on [Texas Finance Code chapter 154](${texas}).`,
      body: `<div class="preneed"><div class="controls stack">${range("price", "Contract price", 2000, 20000, 500, initial.price, usd(initial.price))}${range("earnings", "Trust earnings so far", 0, 3000, 50, initial.earnings, usd(initial.earnings))}${seg("plan", "Payments so far", [["parts", "Three installments"], ["full", "Paid in full"]], initial.plan)}${seg("cancel", "Who cancels, and when", [["first-year", "Buyer, first year"], ["standard", "Buyer, later"], ["seller", "At the seller’s request"]], initial.cancel)}</div><div data-out aria-live="polite">${preneedView(initial, ask<Answer>(request(initial)))}</div></div>`,
    }),
  }) +
  section({
    id: "waiting",
    title: "48 hours that *end after 47*.",
    kicker: "Texas asks for 48 hours between death and cremation unless an official waives them. When the clocks go forward, “the same time two days later” comes an hour early. The kernel reads the wait both ways and holds to the later one.",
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
