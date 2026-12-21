/** The staffing question asked by both the opening scene and the Company chapter: one set of controls moves the other. */
import { simulate, type Lever, type Result } from "../model/night";

export const start: Lever = { calls: 900, crews: 2, bays: 14 };
let lever: Lever = { ...start };
let result: Result | undefined;
const listeners = new Set<() => void>();
export const current = () => ({ lever, result: (result ??= simulate(lever)) });
export function change(next: Partial<Lever>) {
  lever = { ...lever, ...next };
  result = undefined;
  for (const hear of listeners) hear();
}
export const listen = (hear: () => void) => void listeners.add(hear);
export const people = (n: number) => `${n} ${n === 1 ? "crew" : "crews"}`;
