/** A practice company in memory: the project's own ledger and command line, with one night of events already committed. */
import { Disk, run, type Run } from "./wasi";

interface Head {
  seq: string;
  digest: string;
}

/** One line from the engine: an event it committed, or a move it refused. */
export interface Entry {
  id: string;
  /** Seconds since 1970. */
  at: number;
  cell: string;
  bytes: number;
  ok: boolean;
  digest?: string;
  code?: number;
  exit?: number;
  detail?: string;
  /** Only a subsequent, accepted move carries a change to the night's heads. */
  commit?: { previousJournal: string; cell: Head; journal: Head };
}
export interface Night {
  entries: Entry[];
  heads: Record<string, Head>;
  /** The replay certificate: its digest, how many records it covers, and the digest a replay must produce. */
  cert: string;
  records: number;
  output: string;
  ms: number;
}
/** A window onto a ledger file. Offsets count from the start of the file. */
export interface Bytes {
  file: string;
  from: number;
  size: number;
  bytes: number[];
  flipped: number[];
}
export const ROW = 16;
const ROWS = 8;

const HOME = "/co";
/** Six in the morning, Central time, 2 December 2026. */
export const SIX_AM = 1_796_212_800;
/** Scripts have fixed event times. Only an accepted event can advance the reader's clock. */
export const latestAccepted = (now: number, entry: Entry) => entry.ok ? Math.max(now, entry.at) : now;

/** Match a reader's full ledger cut to the writer. Every accepted event adds
 * one record to its ledger and one to the operation journal. */
export function shiftCut(original: Night, changes: Entry[], anchor: { heads: { cell: string; seq: number; digest: string }[] }) {
  if (!original.entries.length || original.entries.length * 2 !== original.records ||
      original.entries.some((e) => !e.ok)) return;
  const counts = new Map<string, number>();
  const count = (e: Entry) => {
    counts.set(e.cell, (counts.get(e.cell) ?? 0) + 1);
    counts.set("CELL-OPJ", (counts.get("CELL-OPJ") ?? 0) + 1);
  };
  original.entries.forEach(count);
  const heads = { ...original.heads };
  if (Object.keys(heads).length !== counts.size) return;
  for (const [cell, n] of counts) if (heads[cell]?.seq !== String(n - 1)) return;

  // Two different decisions can leave every count the same. Follow the
  // writer's journal in order and keep each affected cell's actual head.
  for (const e of changes) {
    if (!e.ok) continue;
    const receipt = e.commit;
    if (!receipt?.previousJournal || receipt.previousJournal !== heads["CELL-OPJ"]?.digest ||
        receipt.cell?.seq !== String(counts.get(e.cell)) || receipt.journal?.seq !== String(counts.get("CELL-OPJ"))) return;
    heads[e.cell] = receipt.cell;
    heads["CELL-OPJ"] = receipt.journal;
    count(e);
  }
  if (!Array.isArray(anchor.heads) || anchor.heads.length !== counts.size) return;
  for (const [cell, n] of counts) {
    const digest = heads[cell]?.digest;
    if (!digest || !/^[0-9a-f]{64}$/.test(digest) ||
        !anchor.heads.some((h) => h.cell === cell && h.seq === n - 1 && h.digest === digest)) return;
  }
  return { heads, counts };
}

/** Read both the cell receipts and the CLI's verification of the entire shift. */
export function verifiedCells(out: string, original: Night, changes: Entry[]) {
  try {
    const { verb, status, exit, world, data, anchor, refusal } = JSON.parse(out);
    const cut = shiftCut(original, changes, anchor);
    if (!cut) return;
    const { heads, counts } = cut;
    if (verb !== "ledger verify" || status !== "ok" || exit !== 0 || refusal !== null || world.kind !== "sim" ||
        world.instance !== "W-night" || world.tenant !== "operator-night" || data.verified !== true ||
        !Array.isArray(data.cells) || data.cells.length !== counts.size) return;
    const rows: [string, number][] = [];
    for (const row of data.cells) {
      const n = counts.get(row.cell);
      if (!n || row.record_count !== String(n) || row.head_seq !== String(n - 1) ||
          row.head_digest !== heads[row.cell]?.digest ||
          row.uncommitted_tail_bytes !== "0" || typeof row.head_digest !== "string" || !/^[0-9a-f]{64}$/.test(row.head_digest)) return;
      rows.push([row.cell, n]);
      counts.delete(row.cell);
    }
    return rows;
  } catch {
    return;
  }
}

/** A private rerun starts at the same night. The night certificate never
 * grows to cover a visitor's choices. */
export interface ShiftReplay {
  night: Night;
  attempts: Entry[];
  verified: string;
}

const ENV = {
  FDCARE_WORLD: "sim:W-night",
  FDCARE_WORLD_CATALOG: `${HOME}/catalog.toml`,
  FDCARE_SESSION: "visitor",
  FDCARE_STORE_ROOT: `${HOME}/ledger`,
  FDCARE_STORE_KEYS: `${HOME}/keys.toml`,
  FDCARE_TENANT: "operator-night",
};
const last = <T>(out: string) => JSON.parse(out.trimEnd().split("\n").at(-1)!) as T;

// Read the public positions written by the company, before any audit reply.
// The CLI remains responsible for authenticating the ledger. The view uses
// these positions only to reject a reply about another shift.
const cells: [slug: string, tag: number, id: string][] = [
  ["custody", 1, "CELL-CUST"], ["case", 2, "CELL-CASE"], ["space", 5, "CELL-SPACE"],
  ["contract", 6, "CELL-CONTRACT"], ["trust", 7, "CELL-TRUST"], ["opj", 14, "CELL-OPJ"],
];
function committedHeads(disk: Disk): Record<string, Head> {
  const heads: Record<string, Head> = {};
  let partition: string | undefined;
  for (const [path, size] of disk.list(`${HOME}/ledger`)) {
    if (!path.endsWith("/head")) continue;
    const [, root, slug] = /^(.*)\/cells\/([^/]+)\/head$/.exec(path) ?? [];
    const cell = cells.find(([name]) => name === slug);
    if (!root || !cell || (partition && root !== partition)) return {};
    const [, tag, id] = cell;
    if (heads[id]) return {};
    partition = root;
    // FilesystemStore::seal_metadata wraps the 81-byte FMT-LEDGER-1
    // CommittedHead in a 12-byte FDM1 header and a 32-byte tag.
    if (size !== 12 + 81 + 32) return {};
    const bytes = disk.read(path);
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    if (view.getUint32(0) !== 0x46444d31 || view.getBigUint64(4, true) !== 81n || bytes[12] !== tag) return {};
    const seq = String(view.getBigUint64(12 + 9, true));
    const digest = Array.from(bytes.subarray(12 + 17, 12 + 49), (b) => b.toString(16).padStart(2, "0")).join("");
    heads[id] = { seq, digest };
  }
  return heads;
}

export class Practice {
  private disk = new Disk();
  private flipped = new Set<number>();
  private readAt = SIX_AM;
  private readonly choices: string[] = [];
  night!: Night;

  constructor(
    private readonly company: WebAssembly.Module,
    private cli?: WebAssembly.Module,
  ) {
    this.restart();
  }

  private play(args: string[]): Run {
    const r = run(this.company, ["company", ...args], { disk: this.disk, now: SIX_AM });
    if (r.code) throw Error(r.err || `the practice company stopped with ${r.code}`);
    return r;
  }

  /** Runs the night from an empty disk. */
  restart() {
    this.disk = new Disk();
    this.flipped.clear();
    this.choices.length = 0;
    const r = this.play(["night", HOME]);
    const entries = r.out
      .trimEnd()
      .split("\n")
      .slice(0, -1)
      .map((l) => JSON.parse(l) as Entry);
    const certificate = last<Pick<Night, "cert" | "records" | "output">>(r.out);
    this.night = { entries, ...certificate, heads: committedHeads(this.disk), ms: r.ms };
    this.readAt = entries.reduce(latestAccepted, SIX_AM);
  }

  /** Tries a move. The ledger changes only if the engine accepts it. */
  move(id: string): Entry & { ms: number } {
    const previousJournal = committedHeads(this.disk)["CELL-OPJ"]?.digest;
    const r = this.play(["move", id, HOME]);
    const entry = last<Entry>(r.out);
    if (entry.ok && previousJournal) {
      const heads = committedHeads(this.disk);
      const cell = heads[entry.cell];
      const journal = heads["CELL-OPJ"];
      if (cell && journal) entry.commit = { previousJournal, cell, journal };
    }
    this.choices.push(id);
    this.readAt = latestAccepted(this.readAt, entry);
    return { ...entry, ms: r.ms };
  }

  /** Reissue only the completed choices on a fresh disk. Compare the
   * CLI's entire deterministic result, including the operation journal. */
  replayAttempts(): ShiftReplay {
    if (!this.choices.length) throw Error("Try a move first.");
    const verify = (p: Practice) => p.fdcare(["ledger", "verify", "--json"]);
    const live = verify(this);
    if (live.code || this.flipped.size) throw Error("Check the books and undo any byte edits before replaying your attempts.");

    const copy = new Practice(this.company, this.cli);
    const attempts = this.choices.map((id) => copy.move(id));
    const rebuilt = verify(copy);
    if (rebuilt.code || rebuilt.out !== live.out) throw Error("The replay ended with different ledger records.");
    return { night: copy.night, attempts, verified: live.out };
  }

  /** Gives this company its command line, which is a larger download. */
  install(cli: WebAssembly.Module) {
    this.cli = cli;
  }
  fdcare(args: string[]): Run {
    if (!this.cli) throw Error("the command line isn’t loaded yet");
    const now = this.readAt;
    return run(this.cli, ["fdcare", ...args], { disk: this.disk, env: { ...ENV, SOURCE_DATE_EPOCH: String(now) }, now });
  }

  /** The file that holds the custody ledger's records. */
  private custody() {
    const file = this.disk.list(`${HOME}/ledger`).find(([path]) => /\/cells\/custody\/.*\.fdlg$/.test(path));
    if (!file) throw Error("the custody ledger has no records");
    return { path: file[0], size: file[1] };
  }
  /** A few rows from the middle of the custody ledger, as bytes on disk. */
  peek(): Bytes {
    const { path, size } = this.custody();
    const from = Math.floor(size / 2 / ROW) * ROW;
    return { file: path.split("/").at(-1)!, from, size, bytes: [...this.disk.read(path).slice(from, from + ROW * ROWS)], flipped: [...this.flipped] };
  }
  /** Flips the lowest bit of one byte, the way a failing disk or a careful cheat would. Flipping it again puts it back. */
  flip(at: number): Bytes {
    const { path, size } = this.custody();
    if (!(at >= 0 && at < size)) throw Error("that byte isn’t in the file");
    const data = this.disk.read(path);
    data[at]! ^= 1;
    this.disk.write(path, data);
    if (!this.flipped.delete(at)) this.flipped.add(at);
    return this.peek();
  }
  mend(): Bytes {
    for (const at of [...this.flipped]) this.flip(at);
    return this.peek();
  }
}
