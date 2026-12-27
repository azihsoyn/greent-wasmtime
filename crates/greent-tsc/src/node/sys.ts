// What the modules of Node have in common: memory that WASI reads and writes,
// from `BASE`, paths, and errors. `__wasi_f(...)` calls WASI's `f`. One thread
// at a time uses the memory: between `__enter()` and `__leave()`.

const BASE = 65536;

export class SystemError extends Error {
  code: string;
  syscall: string;
  path: string;
  constructor(errno: number, syscall: string, path: string) {
    const [code, text] = described(errno);
    super(code + ": " + text + ", " + syscall + (path === "" ? "" : " '" + path + "'"));
    this.code = code;
    this.syscall = syscall;
    this.path = path;
  }
}

function described(errno: number): [string, string] {
  switch (errno) {
    case 2: return ["EACCES", "permission denied"];
    case 8: return ["EBADF", "bad file descriptor"];
    case 10: return ["EBUSY", "resource busy or locked"];
    case 20: return ["EEXIST", "file already exists"];
    case 28: return ["EINVAL", "invalid argument"];
    case 31: return ["EISDIR", "illegal operation on a directory"];
    case 32: return ["ELOOP", "too many symbolic links encountered"];
    case 33: return ["EMFILE", "too many open files"];
    case 37: return ["ENAMETOOLONG", "name too long"];
    case 44: return ["ENOENT", "no such file or directory"];
    case 51: return ["ENOSPC", "no space left on device"];
    case 54: return ["ENOTDIR", "not a directory"];
    case 55: return ["ENOTEMPTY", "directory not empty"];
    case 62: return ["EPERM", "operation not permitted"];
    case 63: return ["EPIPE", "broken pipe"];
    case 68: return ["EROFS", "read-only file system"];
    case 74: return ["EXDEV", "cross-device link not permitted"];
    case 76: return ["EACCES", "no directory that was given to the program holds it (`greent --dir`)"];
    default: return ["EIO", "i/o error (WASI errno " + errno + ")"];
  }
}

// Copies the bytes at `from` in memory.
export function taken(from: number, n: number): __I8 {
  const out = __I8((n + 7) & ~7);
  const at = from | 0;
  for (let i = 0; i < n; i++) out[i] = __load8(at + i);
  return out;
}

export function textAt(from: number, n: number): string { return __utf8(taken(from, n), 0, n); }

// Puts `n` bytes in memory at `to`.
export function put(a: __I8, n: number, to: number): void {
  const at = to | 0;
  for (let i = 0; i < n; i++) __store8(at + i, a[i]);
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

export function writeAll(fd: number, a: __I8, n: number, path: string): void {
  __enter();
  try {
    // What `console.log` has printed comes first.
    __flush();
    __room(16 + 65536);
    let done = 0;
    while (done < n) {
      const part = Math.min(n - done, 65536);
      for (let i = 0; i < part; i++) __store8(BASE + 16 + i, a[done + i]);
      let sent = 0;
      while (sent < part) {
        __store32(BASE, BASE + 16 + sent);
        __store32(BASE + 4, part - sent);
        const e = __wasi_fd_write(fd, BASE, 1, BASE + 8);
        if (e !== 0) throw new SystemError(e, "write", path);
        sent += __load32(BASE + 8);
      }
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
  constructor(fd: number, room: number, path: string) {
    const part = 1048576;
    __room(16 + part);
    let all = __I8((room + 8) & ~7), n = 0, have = (room + 8) & ~7;
    while (true) {
      __store32(BASE, BASE + 16);
      __store32(BASE + 4, part);
      const e = __wasi_fd_read(fd, BASE, 1, BASE + 8);
      if (e !== 0) throw new SystemError(e, "read", path);
      const got = __load32(BASE + 8);
      if (got === 0) break;
      if (n + got > have) {
        const larger = Math.max(have * 2, (n + got + 7) & ~7), more = __I8(larger);
        __copy(more, 0, all, 0, n);
        all = more;
        have = larger;
      }
      for (let i = 0; i < got; i++) all[n + i] = __load8(BASE + 16 + i);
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
    const p = clean(path);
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
