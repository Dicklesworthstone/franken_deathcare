/**
 * Enough of WASI preview 1 to run the project's command line in a page: a disk held in memory,
 * arguments, an environment, a clock, and two output streams. Every command is a fresh process on
 * the same disk, the way a shell runs them.
 */
interface File {
  ino: number;
  data: Uint8Array;
  size: number;
}
interface Dir {
  ino: number;
  entries: Map<string, Node>;
}
type Node = File | Dir;
const isDir = (n: Node | undefined): n is Dir => !!n && "entries" in n;

const ESUCCESS = 0;
const EBADF = 8;
const EEXIST = 20;
const EINVAL = 28;
const EISDIR = 31;
const ENOENT = 44;
const ENOTDIR = 54;
const ENOTEMPTY = 55;
const ENOTSUP = 58;

export class Disk {
  private inodes = 1;
  root: Dir = this.dir();
  dir(): Dir {
    return { ino: this.inodes++, entries: new Map() };
  }
  file(data: Uint8Array = new Uint8Array()): File {
    return { ino: this.inodes++, data, size: data.length };
  }
  /** The directory that holds a path, and the path's last part. */
  parent(path: string, from: Dir = this.root): [Dir, string] | undefined {
    const parts = path.split("/").filter((p) => p && p !== ".");
    const last = parts.pop();
    let at: Node | undefined = from;
    for (const p of parts) {
      if (!isDir(at) || p === "..") return undefined;
      at = at.entries.get(p);
    }
    return isDir(at) ? [at, last ?? ""] : undefined;
  }
  find(path: string, from: Dir = this.root): Node | undefined {
    const at = this.parent(path, from);
    return at && (at[1] ? at[0].entries.get(at[1]) : at[0]);
  }
  read(path: string): Uint8Array {
    const f = this.find(path);
    if (!f || isDir(f)) throw Error(`no file ${path}`);
    return f.data.slice(0, f.size);
  }
  write(path: string, data: Uint8Array) {
    const at = this.parent(path);
    if (!at) throw Error(`no folder for ${path}`);
    const f = at[0].entries.get(at[1]);
    if (isDir(f)) throw Error(`${path} is a folder`);
    if (f) [f.data, f.size] = [data, data.length];
    else at[0].entries.set(at[1], this.file(data));
  }
  /** Every file under a folder, with its size. */
  list(path = "/"): [path: string, size: number][] {
    const out: [string, number][] = [];
    const walk = (n: Node, at: string) => {
      if (isDir(n)) for (const [name, child] of n.entries) walk(child, `${at}/${name}`);
      else out.push([at, n.size]);
    };
    const top = this.find(path);
    if (top) walk(top, path.replace(/\/$/, ""));
    return out;
  }
  /** A separate copy, so a reader can break one and keep the other. */
  clone(): Disk {
    const to = new Disk();
    const copy = (n: Node): Node => (isDir(n) ? { ino: n.ino, entries: new Map([...n.entries].map(([k, v]) => [k, copy(v)])) } : { ino: n.ino, data: n.data.slice(0, n.size), size: n.size });
    to.root = copy(this.root) as Dir;
    to.inodes = this.inodes;
    return to;
  }
}

export interface Run {
  code: number;
  out: string;
  err: string;
  /** Milliseconds from the start of the process to its exit. */
  ms: number;
}
class Exit extends Error {
  constructor(readonly code: number) {
    super(`exit ${code}`);
  }
}
interface Open {
  node: Node;
  at: number;
  append: boolean;
}

/** Runs one command to its end. `now` is the wall clock it sees, in seconds. */
export function run(module: WebAssembly.Module, args: string[], o: { disk: Disk; env?: Record<string, string>; now?: number }): Run {
  const { disk } = o;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  const cstrings = (list: string[]) => list.map((s) => encoder.encode(`${s}\0`));
  const argv = cstrings(args);
  const environ = cstrings(Object.entries(o.env ?? {}).map(([k, v]) => `${k}=${v}`));
  const streams: Uint8Array[][] = [[], [], []];
  const open = new Map<number, Open>([[3, { node: disk.root, at: 0, append: false }]]);
  let nextFd = 4;
  let memory!: WebAssembly.Memory;
  const view = () => new DataView(memory.buffer);
  const bytes = (at: number, n: number) => new Uint8Array(memory.buffer, at, n);
  const str = (at: number, n: number) => decoder.decode(bytes(at, n));
  const started = performance.now();
  const wall = BigInt(Math.round((o.now ?? Date.now() / 1000) * 1000)) * 1_000_000n;

  const strings = (list: Uint8Array[], table: number, buffer: number) => {
    const v = view();
    for (const [i, s] of list.entries()) {
      v.setUint32(table + i * 4, buffer, true);
      bytes(buffer, s.length).set(s);
      buffer += s.length;
    }
    return ESUCCESS;
  };
  const sizes = (list: Uint8Array[], count: number, total: number) => {
    view().setUint32(count, list.length, true);
    view().setUint32(total, list.reduce((n, s) => n + s.length, 0), true);
    return ESUCCESS;
  };
  /** The buffers of a scattered read or write. */
  const vectors = (at: number, n: number) => Array.from({ length: n }, (_, i) => [view().getUint32(at + i * 8, true), view().getUint32(at + i * 8 + 4, true)] as const);
  const grow = (f: File, size: number) => {
    if (size > f.data.length) {
      const wider = new Uint8Array(Math.max(size, f.data.length * 2, 256));
      wider.set(f.data.subarray(0, f.size));
      f.data = wider;
    }
    if (size > f.size) {
      f.data.fill(0, f.size, size);
      f.size = size;
    }
  };
  const writeAt = (f: File, at: number, iovs: number, n: number) => {
    let done = 0;
    for (const [from, len] of vectors(iovs, n)) {
      grow(f, at + done + len);
      f.data.set(bytes(from, len), at + done);
      done += len;
    }
    return done;
  };
  const readAt = (f: File, at: number, iovs: number, n: number) => {
    let done = 0;
    for (const [to, len] of vectors(iovs, n)) {
      const piece = f.data.subarray(Math.min(at + done, f.size), Math.min(at + done + len, f.size));
      bytes(to, piece.length).set(piece);
      done += piece.length;
      if (piece.length < len) break;
    }
    return done;
  };
  const stat = (n: Node, at: number) => {
    const v = view();
    bytes(at, 64).fill(0);
    v.setBigUint64(at, 1n, true);
    v.setBigUint64(at + 8, BigInt(n.ino), true);
    v.setUint8(at + 16, isDir(n) ? 3 : 4);
    v.setBigUint64(at + 24, 1n, true);
    v.setBigUint64(at + 32, BigInt(isDir(n) ? 0 : n.size), true);
    for (const t of [40, 48, 56]) v.setBigUint64(at + t, wall, true);
    return ESUCCESS;
  };
  const folder = (fd: number) => {
    const d = open.get(fd)?.node;
    return isDir(d) ? d : undefined;
  };
  const file = (fd: number) => {
    const f = open.get(fd);
    return f && !isDir(f.node) ? (f as Open & { node: File }) : undefined;
  };
  /** Runs a step on a path's folder and last part. */
  const onPath = (fd: number, at: number, n: number, step: (dir: Dir, name: string, node: Node | undefined) => number) => {
    const from = folder(fd);
    if (!from) return EBADF;
    const found = disk.parent(str(at, n), from);
    return found ? step(found[0], found[1], found[1] ? found[0].entries.get(found[1]) : found[0]) : ENOENT;
  };
  const put64 = (at: number, n: number | bigint) => (view().setBigUint64(at, BigInt(n), true), ESUCCESS);
  const put32 = (at: number, n: number) => (view().setUint32(at, n, true), ESUCCESS);

  const wasi: Record<string, (...a: any[]) => number> = {
    args_sizes_get: (count, total) => sizes(argv, count, total),
    args_get: (table, buffer) => strings(argv, table, buffer),
    environ_sizes_get: (count, total) => sizes(environ, count, total),
    environ_get: (table, buffer) => strings(environ, table, buffer),
    clock_time_get: (id: number, _precision: bigint, at: number) => put64(at, id === 0 ? wall : BigInt(Math.round((performance.now() - started) * 1e6))),
    clock_res_get: (_id: number, at: number) => put64(at, 1000),
    random_get: (at: number, n: number) => {
      // The browser hands out at most 64 KB at a time.
      for (let i = 0; i < n; i += 65_536) crypto.getRandomValues(bytes(at + i, Math.min(65_536, n - i)));
      return ESUCCESS;
    },
    sched_yield: () => ESUCCESS,
    proc_exit: (code: number) => {
      throw new Exit(code);
    },
    fd_prestat_get: (fd: number, at: number) => {
      if (fd !== 3) return EBADF;
      view().setUint32(at, 0, true);
      return put32(at + 4, 1);
    },
    fd_prestat_dir_name: (fd: number, at: number, n: number) => {
      if (fd !== 3 || n < 1) return EBADF;
      bytes(at, 1)[0] = 47;
      return ESUCCESS;
    },
    fd_fdstat_get: (fd: number, at: number) => {
      const f = open.get(fd);
      if (!f && fd > 2) return EBADF;
      bytes(at, 24).fill(0);
      view().setUint8(at, f ? (isDir(f.node) ? 3 : 4) : 2);
      view().setUint16(at + 2, f?.append ? 1 : 0, true);
      put64(at + 8, 0x1fffffffn);
      return put64(at + 16, 0x1fffffffn);
    },
    fd_fdstat_set_flags: () => ESUCCESS,
    fd_filestat_get: (fd: number, at: number) => {
      const f = open.get(fd);
      return f ? stat(f.node, at) : EBADF;
    },
    fd_filestat_set_size: (fd: number, size: bigint) => {
      const f = file(fd);
      if (!f) return EBADF;
      if (Number(size) < f.node.size) f.node.size = Number(size);
      else grow(f.node, Number(size));
      return ESUCCESS;
    },
    fd_filestat_set_times: () => ESUCCESS,
    fd_sync: () => ESUCCESS,
    fd_datasync: () => ESUCCESS,
    fd_advise: () => ESUCCESS,
    fd_close: (fd: number) => (open.delete(fd) ? ESUCCESS : EBADF),
    fd_write: (fd: number, iovs: number, n: number, done: number) => {
      if (fd === 1 || fd === 2) return put32(done, vectors(iovs, n).reduce((sum, [at, len]) => (streams[fd]!.push(bytes(at, len).slice()), sum + len), 0));
      const f = file(fd);
      if (!f) return EBADF;
      if (f.append) f.at = f.node.size;
      const wrote = writeAt(f.node, f.at, iovs, n);
      f.at += wrote;
      return put32(done, wrote);
    },
    fd_pwrite: (fd: number, iovs: number, n: number, at: bigint, done: number) => {
      const f = file(fd);
      return f ? put32(done, writeAt(f.node, Number(at), iovs, n)) : EBADF;
    },
    fd_read: (fd: number, iovs: number, n: number, done: number) => {
      if (fd === 0) return put32(done, 0);
      const f = file(fd);
      if (!f) return open.has(fd) ? EISDIR : EBADF;
      const read = readAt(f.node, f.at, iovs, n);
      f.at += read;
      return put32(done, read);
    },
    fd_pread: (fd: number, iovs: number, n: number, at: bigint, done: number) => {
      const f = file(fd);
      return f ? put32(done, readAt(f.node, Number(at), iovs, n)) : EBADF;
    },
    fd_seek: (fd: number, offset: bigint, whence: number, at: number) => {
      const f = file(fd);
      if (!f) return EBADF;
      const to = [0, f.at, f.node.size][whence]! + Number(offset);
      if (!(to >= 0)) return EINVAL;
      f.at = to;
      return put64(at, to);
    },
    fd_tell: (fd: number, at: number) => {
      const f = file(fd);
      return f ? put64(at, f.at) : EBADF;
    },
    fd_readdir: (fd: number, at: number, room: number, cookie: bigint, used: number) => {
      const d = folder(fd);
      if (!d) return EBADF;
      let n = 0;
      const list = [...d.entries];
      for (let i = Number(cookie); i < list.length && n < room; i++) {
        const [name, node] = list[i]!;
        const text = encoder.encode(name);
        const head = new DataView(new ArrayBuffer(24));
        head.setBigUint64(0, BigInt(i + 1), true);
        head.setBigUint64(8, BigInt(node.ino), true);
        head.setUint32(16, text.length, true);
        head.setUint8(20, isDir(node) ? 3 : 4);
        // An entry that doesn't fit is cut off, which tells the caller to ask again from its cookie.
        for (const part of [new Uint8Array(head.buffer), text]) {
          const piece = part.subarray(0, room - n);
          bytes(at + n, piece.length).set(piece);
          n += piece.length;
        }
      }
      return put32(used, n);
    },
    path_open: (fd: number, _follow: number, at: number, n: number, oflags: number, _rights: bigint, _inherit: bigint, fdflags: number, out: number) =>
      onPath(fd, at, n, (dir, name, found) => {
        const [create, wantDir, exclusive, truncate] = [oflags & 1, oflags & 2, oflags & 4, oflags & 8];
        if (found && create && exclusive) return EEXIST;
        if (!found && !create) return ENOENT;
        if (wantDir && !isDir(found)) return ENOTDIR;
        let node = found;
        if (!node) dir.entries.set(name, (node = disk.file()));
        if (truncate && !isDir(node)) node.size = 0;
        open.set(nextFd, { node, at: 0, append: !!(fdflags & 1) });
        return put32(out, nextFd++);
      }),
    path_filestat_get: (fd: number, _follow: number, at: number, n: number, out: number) => onPath(fd, at, n, (_d, _n, node) => (node ? stat(node, out) : ENOENT)),
    path_filestat_set_times: () => ESUCCESS,
    path_create_directory: (fd: number, at: number, n: number) =>
      onPath(fd, at, n, (dir, name, node) => {
        if (node) return EEXIST;
        dir.entries.set(name, disk.dir());
        return ESUCCESS;
      }),
    path_remove_directory: (fd: number, at: number, n: number) =>
      onPath(fd, at, n, (dir, name, node) => {
        if (!isDir(node)) return node ? ENOTDIR : ENOENT;
        if (node.entries.size) return ENOTEMPTY;
        dir.entries.delete(name);
        return ESUCCESS;
      }),
    path_unlink_file: (fd: number, at: number, n: number) => onPath(fd, at, n, (dir, name, node) => (!node ? ENOENT : isDir(node) ? EISDIR : (dir.entries.delete(name), ESUCCESS))),
    path_rename: (fd: number, at: number, n: number, toFd: number, toAt: number, toN: number) =>
      onPath(fd, at, n, (dir, name, node) => {
        if (!node) return ENOENT;
        return onPath(toFd, toAt, toN, (toDir, toName) => {
          dir.entries.delete(name);
          toDir.entries.set(toName, node);
          return ESUCCESS;
        });
      }),
    path_link: (fd: number, _follow: number, at: number, n: number, toFd: number, toAt: number, toN: number) =>
      onPath(fd, at, n, (_d, _n, node) => (!node ? ENOENT : onPath(toFd, toAt, toN, (toDir, toName, taken) => (taken ? EEXIST : (toDir.entries.set(toName, node), ESUCCESS))))),
    path_symlink: () => ENOTSUP,
    path_readlink: () => EINVAL,
    poll_oneoff: () => ENOTSUP,
  };

  const instance = new WebAssembly.Instance(module, { wasi_snapshot_preview1: wasi });
  memory = instance.exports.memory as WebAssembly.Memory;
  let code = 0;
  try {
    (instance.exports._start as () => void)();
  } catch (error) {
    // A panic ends in a trap, after its message has gone to standard error.
    if (error instanceof WebAssembly.RuntimeError) code = 134;
    else if (error instanceof Exit) code = error.code;
    else throw error;
  }
  const said = (parts: Uint8Array[]) => {
    const d = new TextDecoder();
    return parts.map((p) => d.decode(p, { stream: true })).join("") + d.decode();
  };
  return { code, out: said(streams[1]!), err: said(streams[2]!), ms: performance.now() - started };
}
