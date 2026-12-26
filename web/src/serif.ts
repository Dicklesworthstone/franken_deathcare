/**
 * The italic serif of the green headline words is a subset (tools/serif.py): letters, digits and headline
 * punctuation. A character outside it would draw in the fallback face, so the build check and the share cards
 * refuse a green word that needs one.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dir, "..");
export const serifFont = "media/fonts/serif-italic.woff2";
const record = JSON.parse(readFileSync(join(root, "media/fonts/serif-italic.json"), "utf8")) as { text: string; sha256: string };
export const serifSha256 = record.sha256;
const kept = new Set(record.text);

const decode = (html: string) =>
  html
    .replace(/<[^>]+>/g, "")
    .replace(/&#x([\da-f]+);/gi, (_, hex: string) => String.fromCodePoint(parseInt(hex, 16)))
    .replace(/&#(\d+);/g, (_, dec: string) => String.fromCodePoint(Number(dec)))
    .replaceAll("&nbsp;", "\u00a0")
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&quot;", '"')
    .replaceAll("&amp;", "&");

/** Each green word in `html` that needs a character the subset lacks, with those characters. */
export function serifGaps(html: string): string[] {
  const gaps: string[] = [];
  for (const [, inner] of html.matchAll(/<em class="g">([\s\S]*?)<\/em>/g)) {
    const word = decode(inner!);
    const missing = [...new Set([...word].filter((c) => !kept.has(c)))];
    if (missing.length) {
      gaps.push(`"${word}" needs ${missing.map((c) => JSON.stringify(c)).join(" ")}: add to TEXT in tools/serif.py and run it`);
    }
  }
  return gaps;
}
