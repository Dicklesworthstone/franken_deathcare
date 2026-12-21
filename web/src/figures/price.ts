/** The price request: three fields, and what happens when someone tries to add another. */
import { $, picker, reveal } from "./lib";

export const fields: Record<string, [name: string, answer: string]> = {
  family: ["The family’s name", "Two families asking about the same casket at the same location on the same day get the same number."],
  caller: ["Who is calling", "A competitor, a journalist and a widow hear the same price."],
  payer: ["Who is paying", "Insurance, cash or a county burial fund: the item costs the same. Help under a published assistance program is applied as a payment."],
  time: ["The time of the call", "A call at 02:10 is answered from the list in force, as it would be at noon."],
  channel: ["Phone or in person", "The phone answer and the counter answer come from one list."],
  sentiment: ["How upset they sound", "Nothing in the system measures grief for the pricing code to read."],
};
export const view = (id: string) =>
  `<p class="slot-no"><b>${fields[id]![0]}</b><span>No such field</span></p><p>${fields[id]![1]}</p>`;

export default function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  picker(root, (id) => {
    out.innerHTML = view(id);
    reveal(out);
  });
}
