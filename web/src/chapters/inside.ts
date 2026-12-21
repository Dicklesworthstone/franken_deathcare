import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { actCount, crates, forges, lines, refusalCount, repoRoot, tests } from "../data";
import { night } from "../kernel";
import { family, planUrl } from "../layout";
import { chapterClose, chapterOpen, grouped, icon, section, type Chapter } from "../parts";

/** The crates that decide things. Each may depend only on the others. */
const KERNELS = ["core", "claim", "law", "ledger", "world"];
for (const k of KERNELS) {
  const manifest = Bun.TOML.parse(readFileSync(join(repoRoot, `crates/fdcare-${k}/Cargo.toml`), "utf8")) as { dependencies?: object };
  const outside = Object.keys(manifest.dependencies ?? {}).filter((d) => !d.startsWith("fdcare-"));
  if (outside.length) throw Error(`fdcare-${k} now depends on ${outside.join(", ")}`);
  if (!readFileSync(join(repoRoot, `crates/fdcare-${k}/src/lib.rs`), "utf8").includes("#![forbid(unsafe_code)]")) throw Error(`fdcare-${k} no longer forbids unsafe code`);
}
const goldens = readdirSync(join(repoRoot, "crates/fdcare-cli/tests/goldens/envelopes")).filter((f) => f.endsWith(".json")).length;

export const chapter: Chapter = {
  id: "inside",
  number: "09",
  label: "Inside",
  title: "Nothing here *asks for your trust*.",
  thesis: `${grouped(lines)} lines of Rust and ${grouped(tests)} tests. The five crates that make decisions use no outside packages and forbid unsafe code. Same inputs, same bytes, on any machine: run it yourself and compare the digest.`,
  facts: [
    [grouped(lines), "lines of Rust"],
    [grouped(tests), "tests"],
    ["0", "outside packages in the five kernels"],
    ["256 bits", "in the digest that proves a replay"],
  ],
  sections: [
    ["proof", "How it proves itself"],
    ["code", "Where the code is"],
    ["family", "The Franken suite"],
  ],
  blurb: `${grouped(lines)} lines of Rust, ${grouped(tests)} tests, no outside packages in the kernels, and the same digest on every machine that runs it.`,
  alt: "The whole model town seen from above at night, beside the words: Nothing here asks for your trust. Below is the digest of one night.",
};

/* ---------- How it proves itself ---------- */
const proofs: [tone: string, value: string, name: string, text: string, art: string][] = [
  ["custody", "3", "browser engines, one digest", "Chromium, WebKit and Firefox each run your night from scratch and end on these 64 characters.", `<code class="long">${night.output.match(/.{16}/g)!.join("<br>")}</code>`],
  ["boundary", String(actCount + forges.length), "forgeries the compiler rejects", "Each is a test that passes only when the build fails with the expected error.", `<div class="grid-marks">${`<i>${icon("cross")}</i>`.repeat(actCount + forges.length)}</div>`],
  ["agents", String(goldens), "replies held to the byte", "Recorded command-line output. If a character changes, the test fails and somebody has to explain it.", '<div class="sheet"><i style="--w:72%"></i><i style="--w:46%"></i><i style="--w:88%"></i><i style="--w:60%"></i><i style="--w:34%"></i></div>'],
  ["money", "0", "floating-point numbers in the law", "Money is whole cents and rates are exact fractions, rounded half to even. A third of $100.00 is never $33.333.", '<div class="sum-art"><b>1/3</b><span>of</span><b>$100.00</b><i></i><b>$33.33</b></div>'],
  ["evidence", String(refusalCount), "refusals in one registry", "Codes, recovery steps and exit statuses come from a single file, and a repository check fails when the code and the file disagree.", `<div class="grid-marks fine">${"<i></i>".repeat(120)}</div>`],
  ["company", "1", "bit is enough to fail an audit", "Every record carries a checksum and the digest of the record before it. Change anything and the check stops right there.", `<div class="bits">${Array.from({ length: 48 }, (_, i) => `<i${i === 29 ? ' class="bad"' : ""}>${(i * 7 + (i >> 2)) % 3 ? 0 : 1}</i>`).join("")}</div>`],
];

/* ---------- The code, sized by lines ---------- */
const parts: Record<string, string> = {
  xtask: "Checks and generators",
  "fdcare-core": "Units, acts, records",
  "fdcare-cli": "Command line",
  "fdcare-ledger": "Ledger and replay",
  "fdcare-world": "Custody, queues, demand",
  "fdcare-claim": "Claims and evidence",
  "fdcare-runtime": "Planning and effects",
  closures: "Data import",
  "fdcare-law": "Rules and clocks",
  "fdcare-sealer": "Sealed scoring",
  "fdcare-gym": "",
};
for (const c of crates) if (parts[c.name] === undefined) throw Error(`No words for the crate ${c.name}`);
interface Tile {
  x: number;
  y: number;
  w: number;
  h: number;
}
/** Splits a box so each tile's area matches its value, always cutting the longer side. Values come largest first. `aspect` is the box's width over its height on screen. */
export function treemap(values: number[], aspect: number, box: Tile = { x: 0, y: 0, w: 100, h: 100 }): Tile[] {
  if (values.length < 2) return values.length ? [box] : [];
  const sum = values.reduce((a, b) => a + b, 0);
  let cut = 1;
  let head = values[0]!;
  while (cut < values.length - 1 && Math.abs(head + values[cut]! - sum / 2) < Math.abs(head - sum / 2)) head += values[cut++]!;
  const share = head / sum;
  const wide = box.w * aspect > box.h * 1.15;
  const [a, b] = wide
    ? [{ ...box, w: box.w * share }, { ...box, x: box.x + box.w * share, w: box.w * (1 - share) }]
    : [{ ...box, h: box.h * share }, { ...box, y: box.y + box.h * share, h: box.h * (1 - share) }];
  return [...treemap(values.slice(0, cut), aspect, a), ...treemap(values.slice(cut), aspect, b)];
}
const big = crates.filter((c) => parts[c.name]);
/** One arrangement for a wide screen and one for a phone. */
const [across, tall] = [3, 0.62].map((aspect) => treemap(big.map((c) => c.lines), aspect)) as [Tile[], Tile[]];
const place = (t: Tile, prefix: string) => `--${prefix}x:${t.x.toFixed(2)}%;--${prefix}y:${t.y.toFixed(2)}%;--${prefix}w:${t.w.toFixed(2)}%;--${prefix}h:${t.h.toFixed(2)}%`;
const kernelNames = new Set(KERNELS.map((k) => `fdcare-${k}`));
const codeMap = `<ul class="treemap reveal">${big
  .map(
    (c, i) =>
      `<li class="${kernelNames.has(c.name) ? "" : "tool"}" style="${place(across[i]!, "")};${place(tall[i]!, "p")}"><div><b>${parts[c.name]}</b><code>${c.name}</code><span>${grouped(c.lines)} lines<small>${grouped(c.tests)} tests</small></span></div></li>`,
  )
  .join("")}</ul><p class="treemap-key reveal"><span>The five kernels, no outside packages</span><span class="tool">Everything around them</span></p>`;

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "proof",
    title: "Checks that *run without us*.",
    kicker: "A system that touches the dead and other people’s money should be able to show its work to somebody who doesn’t believe it.",
    body: `<ul class="proofs reveal">${proofs.map(([tone, value, name, text, art]) => `<li class="on-${tone}"><div class="proof-art" aria-hidden="true">${art}</div><p class="proof-n"><b>${value}</b>${name}</p><p>${text}</p></li>`).join("")}</ul>`,
  }) +
  section({
    id: "code",
    title: `${grouped(lines)} lines, *by what they do*.`,
    kicker: "Areas are to scale. The bright blocks decide things: custody, law, money, evidence. The largest dark one holds the generators and checks that keep registries, code and evidence in step.",
    more: ["Read the design", planUrl],
    body: codeMap,
  }) +
  section({
    id: "family",
    title: "One of *a growing suite*.",
    kicker: "Each Franken project takes on a serious business and gives agents a place to work where the rules hold.",
    body: `<ul class="siblings reveal">${family.map(([to, name, what]) => `<li><a href="${to}"><b>${name}${icon("out")}</b><span>${what}</span></a></li>`).join("")}</ul>`,
  }) +
  chapterClose;
