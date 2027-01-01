// What the modules of Node have in common: memory that WASI reads and writes,
// from `BASE`, paths, and errors. `__wasi_f(...)` calls WASI's `f`. One thread
// at a time uses the memory: between `__enter()` and `__leave()`.

const BASE = 65536;

export class SystemError extends Error {
  errno: number;
  code: string;
  syscall: string;
  declare path?: string;
  declare dest?: string;
  constructor(errno: number, syscall: string, path: string, dest?: string) {
    const [code, text, number] = described(errno);
    super(code + ": " + text + ", " + syscall + (path === "" ? "" : " '" + path + "'") + (dest === undefined ? "" : " -> '" + dest + "'"));
    this.errno = -number;
    this.code = code;
    this.syscall = syscall;
    if (path !== "") this.path = path;
    if (dest !== undefined) this.dest = dest;
  }
}

// The name, the text and the number that Linux has for it.
function described(errno: number): [string, string, number] {
  switch (errno) {
    case 2: return ["EACCES", "permission denied", 13];
    case 8: return ["EBADF", "bad file descriptor", 9];
    case 10: return ["EBUSY", "resource busy or locked", 16];
    case 20: return ["EEXIST", "file already exists", 17];
    case 28: return ["EINVAL", "invalid argument", 22];
    case 31: return ["EISDIR", "illegal operation on a directory", 21];
    case 32: return ["ELOOP", "too many symbolic links encountered", 40];
    case 33: return ["EMFILE", "too many open files", 24];
    case 37: return ["ENAMETOOLONG", "name too long", 36];
    case 44: return ["ENOENT", "no such file or directory", 2];
    case 51: return ["ENOSPC", "no space left on device", 28];
    case 54: return ["ENOTDIR", "not a directory", 20];
    case 55: return ["ENOTEMPTY", "directory not empty", 39];
    case 62: return ["EPERM", "operation not permitted", 1];
    case 63: return ["EPIPE", "broken pipe", 32];
    case 68: return ["EROFS", "read-only file system", 30];
    case 74: return ["EXDEV", "cross-device link not permitted", 18];
    case 76: return ["EACCES", "no directory that was given to the program holds it (`greent --dir`)", 13];
    default: return ["EIO", "i/o error (WASI errno " + errno + ")", 5];
  }
}

// Copies the bytes at `from` in memory.
export function taken(from: number, n: number): __I8 {
  const out = __I8((n + 7) & ~7);
  const at = from | 0;
  __loadBytes(out, 0, at, n | 0);
  return out;
}

export function textAt(from: number, n: number): string { return __utf8(taken(from, n), 0, n); }

// Puts `n` bytes in memory at `to`.
export function put(a: __I8, n: number, to: number): void {
  const at = to | 0;
  __storeBytes(a, 0, at, n | 0);
}

// The strings that `args_get` or `environ_get` gives.
export function strings(environ: boolean): string[] {
  __enter();
  try {
    __room(8);
    if (environ) __wasi_environ_sizes_get(BASE, BASE + 4);
    else __wasi_args_sizes_get(BASE, BASE + 4);
    const count = __load32(BASE), size = __load32(BASE + 4), at = BASE + count * 4;
    __room(count * 4 + size);
    if (environ) __wasi_environ_get(BASE, at);
    else __wasi_args_get(BASE, at);
    const out: string[] = [];
    for (let i = 0; i < count; i++) {
      const from = __load32(BASE + i * 4);
      let to = from;
      while (__load8(to) !== 0) to++;
      out.push(textAt(from, to - from));
    }
    return out;
  } finally {
    __leave();
  }
}

// The most that is in memory at once.
const PART = 1048576;

// Writes the `n` bytes that are in memory.
function send(fd: number, n: number, path: string): void {
  let sent = 0;
  while (sent < n) {
    __store32(BASE, BASE + 16 + sent);
    __store32(BASE + 4, n - sent);
    const e = __wasi_fd_write(fd, BASE, 1, BASE + 8);
    if (e !== 0) throw new SystemError(e, "write", path);
    sent += __load32(BASE + 8);
  }
}

export function writeText(fd: number, s: string): void {
  const n = s.length, u = __units(s);
  let done = 0;
  __enter();
  try {
    __flush();
    __room(16 + Math.min(n, PART));
    while (done < n) {
      const part = Math.min(n - done, PART), got = __storeAscii(u, done | 0, BASE + 16, part | 0);
      send(fd, got, "");
      done += got;
      if (got < part) break;
    }
  } finally {
    __leave();
  }
  if (done === n) return;
  const rest = done === 0 ? s : s.slice(done);
  writeAll(fd, __bytes(rest), __size8(rest), "");
}

export function writeAll(fd: number, a: __I8, n: number, path: string): void {
  __enter();
  try {
    // What `console.log` has printed comes first.
    __flush();
    __room(16 + Math.min(n, PART));
    let done = 0;
    while (done < n) {
      const part = Math.min(n - done, PART);
      __storeBytes(a, done | 0, BASE + 16, part | 0);
      send(fd, part, path);
      done += part;
    }
  } finally {
    __leave();
  }
}

// Everything up to the end of the file, and how much that is.
export class Contents {
  bytes: __I8 = __I8(0);
  size: number = 0;
  // All of it, if that is asked for and simple.
  text: string | null = null;
  constructor(fd: number, room: number, path: string, text: boolean) {
    const part = text && room >= PART && room < 16 * PART ? room + 1 : PART;
    __room(16 + part);
    let all = __I8(0), n = 0, have = 0, end = false;
    while (!end) {
      let got = 0;
      while (got < part) {
        __store32(BASE, BASE + 16 + got);
        __store32(BASE + 4, part - got);
        const e = __wasi_fd_read(fd, BASE, 1, BASE + 8);
        if (e !== 0) throw new SystemError(e, "read", path);
        const more = __load32(BASE + 8);
        if (more === 0) { end = true; break; }
        got += more;
      }
      if (text && end && n === 0) {
        // Text goes into a string at once, if it is all ASCII.
        const units = __I16(got);
        if (__loadAscii(units, 0, BASE + 16, got | 0) === got) { this.text = __ofUnits(units); return; }
      }
      if (n === 0) {
        have = (Math.max(room, got) + 7) & ~7;
        all = __I8(have);
      }
      if (n + got > have) {
        const larger = Math.max(have * 2, (n + got + 7) & ~7), more = __I8(larger);
        __copy(more, 0, all, 0, n);
        all = more;
        have = larger;
      }
      __loadBytes(all, n | 0, BASE + 16, got | 0);
      n += got;
    }
    this.bytes = all;
    this.size = n;
  }
}

// The directories that greent's `--dir` gave.
class Dir { fd: number; name: string; constructor(fd: number, name: string) { this.fd = fd; this.name = name; } }
let given: Dir[] | null = null;
function dirs(): Dir[] {
  if (given !== null) return given;
  const out: Dir[] = [];
  __room(8);
  for (let fd = 3; __wasi_fd_prestat_get(fd, BASE) === 0; fd++) {
    if (__load8(BASE) !== 0) continue;
    const n = __load32(BASE + 4);
    __room(n);
    if (__wasi_fd_prestat_dir_name(fd, BASE, n) !== 0) continue;
    const name = clean(textAt(BASE, n));
    out.push(new Dir(fd, name));
  }
  given = out;
  return out;
}
// Without `./` at the start and `/` at the end.
function clean(p: string): string {
  while (p.startsWith("./")) p = p.slice(2);
  while (p.length > 1 && p.endsWith("/")) p = p.slice(0, -1);
  return p === "" ? "." : p;
}

// A path in one of those directories. Its text is in memory from `at` on.
export class Place {
  fd: number;
  at: number;
  size: number;
  constructor(path: string, syscall: string, at: number) {
    let p = clean(path);
    // From the working directory, if the directories have only full names.
    if (!p.startsWith("/") && !dirs().some((d) => !d.name.startsWith("/"))) {
      const cwd = strings(true).find((s) => s.startsWith("PWD="));
      if (cwd !== undefined) p = clean(cwd.slice(4) + "/" + p);
    }
    let fd = -1, rest = "", longest = -1;
    for (const d of dirs()) {
      const inside = d.name === "." ? !p.startsWith("/") : p === d.name || p.startsWith(d.name === "/" ? "/" : d.name + "/");
      const length = d.name === "." ? 0 : d.name.length;
      if (!inside || length <= longest) continue;
      longest = length;
      fd = d.fd;
      rest = p.slice(length);
      while (rest.startsWith("/")) rest = rest.slice(1);
    }
    if (fd < 0 && p.startsWith("/")) {
      // By its full name, in the working directory.
      const here = dirs().find((d) => d.name === "."), cwd = clean(strings(true).find((s) => s.startsWith("PWD="))?.slice(4) ?? "/");
      if (here !== undefined && (p === cwd || p.startsWith(cwd === "/" ? "/" : cwd + "/"))) {
        fd = here.fd;
        rest = p.slice(cwd.length);
        while (rest.startsWith("/")) rest = rest.slice(1);
      }
    }
    if (fd < 0) throw new SystemError(path === "" ? 44 : 76, syscall, path);
    const text = __bytes(rest === "" ? "." : rest);
    const n = __size8(rest === "" ? "." : rest);
    __room(at - BASE + n);
    put(text, n, at);
    this.fd = fd;
    this.at = at;
    this.size = n;
  }
}
export const PATH = BASE + 128;

// The type of an open file, or 0: 2 is a character device, 3 a directory, 4 a
// file.
export function fileType(fd: number): number {
  __enter();
  try {
    __room(32);
    return __wasi_fd_fdstat_get(fd, BASE) === 0 ? __load8(BASE) : 0;
  } finally {
    __leave();
  }
}

// `n` random bytes.
export function randomInto(to: Uint8Array, from: number, n: number): void {
  __enter();
  try {
    const most = 65536;
    __room(most);
    for (let done = 0; done < n; done += most) {
      const size = Math.min(most, n - done);
      __wasi_random_get(BASE, size);
      for (let i = 0; i < size; i++) to[from + done + i] = __load8(BASE + i);
    }
  } finally {
    __leave();
  }
}
