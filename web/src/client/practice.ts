/** A practice company in memory: the project's own ledger and command line, with one night of events already committed. */
import { Disk, run, type Run } from "./wasi";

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
  detail?: string;
}
export interface Night {
  entries: Entry[];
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
const ENV = {
  FDCARE_WORLD: "sim:W-night",
  FDCARE_WORLD_CATALOG: `${HOME}/catalog.toml`,
  FDCARE_SESSION: "visitor",
  FDCARE_STORE_ROOT: `${HOME}/ledger`,
  FDCARE_STORE_KEYS: `${HOME}/keys.toml`,
  FDCARE_TENANT: "operator-night",
};
const last = <T>(out: string) => JSON.parse(out.trimEnd().split("\n").at(-1)!) as T;

export class Practice {
  private disk = new Disk();
  private flipped = new Set<number>();
  private readAt = SIX_AM;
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
    const r = this.play(["night", HOME]);
    const entries = r.out
      .trimEnd()
      .split("\n")
      .slice(0, -1)
      .map((l) => JSON.parse(l) as Entry);
    this.night = { entries, ...last<Pick<Night, "cert" | "records" | "output">>(r.out), ms: r.ms };
    this.readAt = entries.reduce(latestAccepted, SIX_AM);
  }

  /** Tries a move. The ledger changes only if the engine accepts it. */
  move(id: string): Entry & { ms: number } {
    const r = this.play(["move", id, HOME]);
    const entry = last<Entry>(r.out);
    this.readAt = latestAccepted(this.readAt, entry);
    return { ...entry, ms: r.ms };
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
