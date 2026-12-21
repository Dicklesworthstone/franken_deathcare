/** A hand-off between two holders. One signature moves nobody, and an unanswered one ends in "unknown". */
import { $ } from "./lib";

export interface State {
  give: boolean;
  receive: boolean;
  lapsed: boolean;
}
export const initial: State = { give: false, receive: false, lapsed: false };
type Line = [tone: "idle" | "warn" | "bad" | "good", code: string, head: string, text: string];
export function outcome(s: State): Line {
  if (s.lapsed) return ["bad", "127", "Custody is unknown", "The second signature never came. The ledger won’t guess where the person is. A licensed human has to find out and close the discrepancy."];
  if (s.give && s.receive) return ["good", "", "Custody has moved", "Both legs carry the same tag digest, so the ledger records one transfer with two signers."];
  if (s.give || s.receive)
    return ["warn", "126", "Custody hasn’t moved", `Only the ${s.give ? "releasing" : "receiving"} side has signed. The person stays with the first holder, and nothing downstream can start.`];
  return ["idle", "", "Nothing has moved", "The person is with the hospital. The funeral home’s van is at the door."];
}
const side = (role: "give" | "receive", name: string, place: string, on: boolean, off: boolean) =>
  `<div class="side${on ? " signed" : ""}"><p>${place}</p><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2.8c3.4 4 5.2 7 5.2 10a5.2 5.2 0 0 1-10.4 0c0-3 1.8-6 5.2-10z"/></svg><button type="button" class="btn sm" data-sign="${role}"${on || off ? " disabled" : ""}>${on ? "Signed" : name}</button></div>`;

export function view(s: State) {
  const [tone, code, head, text] = outcome(s);
  const started = s.give || s.receive;
  const done = s.lapsed || (s.give && s.receive);
  return `<div class="handoff ${tone}"><div class="sides">${side("give", "Sign the release", "Hospital", s.give, s.lapsed)}<span class="leg${s.give ? " a" : ""}${s.receive ? " b" : ""}" aria-hidden="true"></span>${side("receive", "Sign the receipt", "Funeral home", s.receive, s.lapsed)}</div>
<div class="handoff-say" aria-live="polite"><p><b>${head}</b>${code ? `<code>${code}</code>` : ""}</p><p>${text}</p></div>
<div class="handoff-tools">${done ? '<button type="button" class="btn sm" data-again>Start again</button>' : `<button type="button" class="btn sm" data-lapse${started ? "" : " disabled"}>Let the signing window lapse</button>`}</div></div>`;
}

export default function mount(root: HTMLElement) {
  let s: State = { ...initial };
  const out = $(root, "[data-out]");
  out.addEventListener("click", (event) => {
    const b = (event.target as Element).closest<HTMLButtonElement>("button");
    if (!b) return;
    if (b.dataset.sign) s = { ...s, [b.dataset.sign]: true };
    else if ("lapse" in b.dataset) s = { ...s, lapsed: true };
    else s = { ...initial };
    out.innerHTML = view(s);
    out.querySelector<HTMLButtonElement>("button:not([disabled])")?.focus({ preventScroll: true });
  });
}
