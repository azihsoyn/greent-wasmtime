import { Contents, PATH, Place, SystemError, put, randomInto, strings, taken, textAt, writeAll, writeText } from "greent:sys";

const BASE = 65536;
// WASI's rights: fd_read, fd_seek, fd_tell, fd_readdir, fd_filestat_get; and
// fd_write.
const READ = 2 + 4 + 32 + 16384 + 2097152, WRITE = 64;

import { resolve as absolute } from "path";

type Encoding = { encoding?: string | null; flag?: string };

// For `greent:files`.
export function __openToRead(path: string): number { return opened(path, 0, READ, false); }
export function __openToWrite(path: string, flags: string): number { return opened(path, flags === "a" ? 1 : flags === "wx" ? 1 + 4 : 1 + 8, WRITE, flags === "a"); }

function opened(path: string, flags: number, rights: number, append: boolean): number {
  const p = new Place(path, "open", PATH);
  const e = __wasi_path_open(p.fd, 1, p.at, p.size, flags, rights, 0, append ? 1 : 0, BASE);
  if (e !== 0) throw new SystemError(e, "open", path);
  return __load32(BASE);
}

function encoding(o: string | Encoding | null | undefined): string | null {
  const e = o === null || o === undefined ? null : typeof o === "string" ? o : o.encoding ?? null;
  if (e !== null && e !== "utf8" && e !== "utf-8") throw new TypeError("the encoding '" + e + "' is not supported yet");
  return e;
}

export function readFileSync(path: string | number): Buffer;
export function readFileSync(path: string | number, options: null | { encoding?: null; flag?: string }): Buffer;
export function readFileSync(path: string | number, options: string | { encoding: string; flag?: string }): string;
export function readFileSync(path: string | number, options?: string | Encoding | null): string | Buffer {
  __enter();
  try {
    const text = encoding(options) !== null;
    const fd = typeof path === "number" ? path : path === "/dev/stdin" ? 0 : opened(path, 0, READ, false);
    const name = typeof path === "number" ? "" : path;
    __wasi_fd_filestat_get(fd, BASE);
    if (__load8(BASE + 16) === 3) {
      __wasi_fd_close(fd);
      throw new SystemError(31, "read", "");
    }
    let all: Contents;
    try {
      all = new Contents(fd, typeof path === "string" ? __load64(BASE + 32) : 0, name, text);
    } finally {
      if (typeof path === "string" && fd !== 0) __wasi_fd_close(fd);
    }
    if (all.text !== null) return all.text;
    return text ? __utf8(all.bytes, 0, all.size) : __buffer(all.bytes, all.size);
  } finally {
    __leave();
  }
}

function store(path: string | number, data: string | Uint8Array, flags: number, append: boolean): void {
  __enter();
  try {
    const fd = typeof path === "number" ? path : opened(path, flags, WRITE, append);
    try {
      if (typeof data === "string") writeText(fd, data);
      else writeAll(fd, __raw(data), data.length, "");
    } finally {
      if (typeof path === "string") __wasi_fd_close(fd);
    }
  } finally {
    __leave();
  }
}
export function writeFileSync(path: string | number, data: string | Uint8Array, options?: string | Encoding | null): void {
  encoding(options);
  const flag = options !== null && options !== undefined && typeof options !== "string" ? options.flag ?? "w" : "w";
  if (flag === "a") store(path, data, 1, true);
  else if (flag === "wx") store(path, data, 1 + 4, false);
  else store(path, data, 1 + 8, false);
}
export function appendFileSync(path: string | number, data: string | Uint8Array, options?: string | Encoding | null): void {
  encoding(options);
  store(path, data, 1, true);
}

export class Stats {
  size: number;
  atimeMs: number;
  mtimeMs: number;
  ctimeMs: number;
  nlink: number;
  private kind: number;
  constructor() {
    this.kind = __load8(BASE + 16);
    this.nlink = __load64(BASE + 24);
    this.size = __load64(BASE + 32);
    this.atimeMs = __load64(BASE + 40) / 1000000;
    this.mtimeMs = __load64(BASE + 48) / 1000000;
    this.ctimeMs = __load64(BASE + 56) / 1000000;
  }
  get atime(): Date { return new Date(this.atimeMs); }
  get mtime(): Date { return new Date(this.mtimeMs); }
  get ctime(): Date { return new Date(this.ctimeMs); }
  // WASI does not tell when a file was made.
  get birthtimeMs(): number { return this.ctimeMs; }
  get birthtime(): Date { return new Date(this.ctimeMs); }
  isDirectory(): boolean { return this.kind === 3; }
  isFile(): boolean { return this.kind === 4; }
  isSymbolicLink(): boolean { return this.kind === 7; }
  isBlockDevice(): boolean { return this.kind === 1; }
  isCharacterDevice(): boolean { return this.kind === 2; }
  isSocket(): boolean { return this.kind === 5 || this.kind === 6; }
  isFIFO(): boolean { return false; }
}
function look(path: string, follow: number, name: string): Stats {
  __enter();
  try {
    const p = new Place(path, name, PATH);
    const e = __wasi_path_filestat_get(p.fd, follow, p.at, p.size, BASE);
    if (e !== 0) throw new SystemError(e, name, path);
    return new Stats();
  } finally {
    __leave();
  }
}
// Or `undefined` if there is nothing there.
function found(path: string, follow: number, name: string): Stats | undefined {
  try {
    return look(path, follow, name);
  } catch (e) {
    if (e instanceof SystemError && (e.code === "ENOENT" || e.code === "ENOTDIR")) return undefined;
    throw e;
  }
}
export function statSync(path: string): Stats;
export function statSync(path: string, options: { throwIfNoEntry?: boolean }): Stats | undefined;
export function statSync(path: string, options?: { throwIfNoEntry?: boolean }): Stats | undefined { return options?.throwIfNoEntry === false ? found(path, 1, "stat") : look(path, 1, "stat"); }
export function lstatSync(path: string): Stats;
export function lstatSync(path: string, options: { throwIfNoEntry?: boolean }): Stats | undefined;
export function lstatSync(path: string, options?: { throwIfNoEntry?: boolean }): Stats | undefined { return options?.throwIfNoEntry === false ? found(path, 0, "lstat") : look(path, 0, "lstat"); }
export function readlinkSync(path: string): string {
  __enter();
  try {
    const p = new Place(path, "readlink", PATH), at = p.at + p.size, most = 4096;
    __room(at - BASE + most);
    const e = __wasi_path_readlink(p.fd, p.at, p.size, at, most, BASE);
    if (e !== 0) throw new SystemError(e, "readlink", path);
    return textAt(at, __load32(BASE));
  } finally {
    __leave();
  }
}
// The names of the directories to `path`, one after the other; each that is a
// link is replaced.
export function realpathSync(path: string): string {
  const rest = absolute(path).split("/").reverse();
  let at = "", links = 0;
  while (rest.length > 0) {
    const name = rest.pop()!;
    if (name === "" || name === ".") continue;
    if (name === "..") {
      at = at.slice(0, Math.max(0, at.lastIndexOf("/")));
      continue;
    }
    const next = at + "/" + name;
    if (!look(next, 0, "lstat").isSymbolicLink()) {
      at = next;
      continue;
    }
    if (++links > 40) throw new SystemError(32, "realpath", path);
    const to = readlinkSync(next);
    if (to.startsWith("/")) at = "";
    for (const n of to.split("/").reverse()) rest.push(n);
  }
  return at === "" ? "/" : at;
}
export function existsSync(path: string): boolean {
  __enter();
  try {
    try {
      look(path, 1, "access");
      return true;
    } catch {
      return false;
    }
  } finally {
    __leave();
  }
}

export class Dirent {
  name: string;
  parentPath: string;
  #kind: number;
  constructor(name: string, parentPath: string, kind: number) { this.name = name; this.parentPath = parentPath; this.#kind = kind; }
  isDirectory(): boolean { return this.#kind === 3; }
  isFile(): boolean { return this.#kind === 4; }
  isSymbolicLink(): boolean { return this.#kind === 7; }
  isBlockDevice(): boolean { return this.#kind === 1; }
  isCharacterDevice(): boolean { return this.#kind === 2; }
  isSocket(): boolean { return this.#kind === 5 || this.#kind === 6; }
  isFIFO(): boolean { return false; }
}
type Listing = { withFileTypes?: false; recursive?: boolean; encoding?: string | null };
type Typed = { withFileTypes: true; recursive?: boolean; encoding?: string | null };
function under(path: string, name: string): string { return path === "" ? name : path.endsWith("/") ? path + name : path + "/" + name; }
export function readdirSync(path: string): string[];
export function readdirSync(path: string, options: Typed): Dirent[];
export function readdirSync(path: string, options: string | null | Listing): string[];
export function readdirSync(path: any, options?: any): any { return listing(path, options); }
function listing(path: string, options: any): any {
  if (typeof options === "object" && options !== null) {
    if (options.withFileTypes) return entries(path, !!options.recursive);
    if (options.recursive) return entries(path, true).map((e) => (e.parentPath === path ? "" : e.parentPath.slice(path.length + (path.endsWith("/") ? 0 : 1)) + "/") + e.name);
  }
  if (options === "buffer" || options?.encoding === "buffer") throw new Error("`readdir` cannot give names as buffers yet");
  return listed(path).map((e) => e.name);
}
function entries(path: string, recursive: boolean): Dirent[] {
  const all = listed(path);
  if (recursive) for (let i = 0; i < all.length; i++) {
    const e = all[i];
    if (e.isDirectory()) for (const inner of listed(under(e.parentPath, e.name))) all.push(inner);
  }
  return all;
}
function listed(path: string): Dirent[] {
  __enter();
  try {
    const out: Dirent[] = [];
    const p = new Place(path, "scandir", PATH);
    const e = __wasi_path_open(p.fd, 1, p.at, p.size, 2, READ, 0, 0, BASE);
    if (e !== 0) throw new SystemError(e, "scandir", path);
    const fd = __load32(BASE), size = 65536;
    __room(8 + size);
    let cookie = 0;
    while (true) {
      const e = __wasi_fd_readdir(fd, BASE + 8, size, cookie, BASE);
      if (e !== 0) {
        __wasi_fd_close(fd);
        throw new SystemError(e, "scandir", path);
      }
      const used = __load32(BASE), end = BASE + 8 + used;
      let at = BASE + 8, any = false;
      while (at + 24 <= end) {
        const n = __load32(at + 16);
        if (at + 24 + n > end) break;
        cookie = __load64(at);
        const name = textAt(at + 24, n);
        if (name !== "." && name !== "..") out.push(new Dirent(name, path, __load8(at + 20)));
        at += 24 + n;
        any = true;
      }
      if (used < size || !any) break;
    }
    __wasi_fd_close(fd);
    return out.sort((a, b) => a.name < b.name ? -1 : a.name > b.name ? 1 : 0);
  } finally {
    __leave();
  }
}

export function mkdirSync(path: string, options?: { recursive?: boolean }): void {
  __enter();
  try {
    if (options?.recursive === true) {
      if (existsSync(path)) return;
      const cut = path.lastIndexOf("/");
      if (cut > 0) mkdirSync(path.slice(0, cut), options);
    }
    const p = new Place(path, "mkdir", PATH);
    const e = __wasi_path_create_directory(p.fd, p.at, p.size);
    if (e !== 0) throw new SystemError(e, "mkdir", path);
  } finally {
    __leave();
  }
}
export function unlinkSync(path: string): void {
  __enter();
  try {
    const p = new Place(path, "unlink", PATH);
    const e = __wasi_path_unlink_file(p.fd, p.at, p.size);
    if (e !== 0) throw new SystemError(e, "unlink", path);
  } finally {
    __leave();
  }
}
export function rmdirSync(path: string): void {
  __enter();
  try {
    const p = new Place(path, "rmdir", PATH);
    const e = __wasi_path_remove_directory(p.fd, p.at, p.size);
    if (e !== 0) throw new SystemError(e, "rmdir", path);
  } finally {
    __leave();
  }
}
export function rmSync(path: string, options?: { recursive?: boolean; force?: boolean }): void {
  __enter();
  try {
    if (options?.force === true) {
      try { lstatSync(path); } catch { return; }
    }
    if (!lstatSync(path).isDirectory()) return unlinkSync(path);
    if (options?.recursive !== true) throw new SystemError(31, "rm", path);
    for (const name of readdirSync(path)) rmSync(path + "/" + name, options);
    rmdirSync(path);
  } finally {
    __leave();
  }
}
export function renameSync(from: string, to: string): void {
  __enter();
  try {
    const a = new Place(from, "rename", PATH), b = new Place(to, "rename", PATH + a.size);
    const e = __wasi_path_rename(a.fd, a.at, a.size, b.fd, b.at, b.size);
    if (e !== 0) throw new SystemError(e, "rename", from, to);
  } finally {
    __leave();
  }
}
export function copyFileSync(from: string, to: string, mode: number = 0): void {
  const data = readFileSync(from);
  if ((mode & 1) !== 0 && existsSync(to)) throw new SystemError(20, "copyfile", from, to);
  writeFileSync(to, data);
}

class Constants { F_OK: number = 0; R_OK: number = 4; W_OK: number = 2; X_OK: number = 1; COPYFILE_EXCL: number = 1; COPYFILE_FICLONE: number = 2; COPYFILE_FICLONE_FORCE: number = 4;
  // Those of Linux.
  O_RDONLY: number = 0; O_WRONLY: number = 1; O_RDWR: number = 2; O_CREAT: number = 64; O_EXCL: number = 128; O_NOCTTY: number = 256; O_TRUNC: number = 512; O_APPEND: number = 1024; O_NONBLOCK: number = 2048; O_DSYNC: number = 4096;
  O_DIRECTORY: number = 65536; O_NOFOLLOW: number = 131072; O_SYNC: number = 1052672;
  S_IFMT: number = 61440; S_IFREG: number = 32768; S_IFDIR: number = 16384; S_IFCHR: number = 8192; S_IFBLK: number = 24576; S_IFIFO: number = 4096; S_IFLNK: number = 40960; S_IFSOCK: number = 49152;
  S_IRWXU: number = 448; S_IRUSR: number = 256; S_IWUSR: number = 128; S_IXUSR: number = 64; S_IRWXG: number = 56; S_IRGRP: number = 32; S_IWGRP: number = 16; S_IXGRP: number = 8; S_IRWXO: number = 7; S_IROTH: number = 4; S_IWOTH: number = 2; S_IXOTH: number = 1; }
export const constants = new Constants();
// WASI does not tell who may do what: this only asks whether the file exists.
export function accessSync(path: string, mode?: number): void { look(path, 1, "access"); }
export function mkdtempSync(prefix: string): string {
  const letters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
  while (true) {
    const from = new Uint8Array(6);
    randomInto(from, 0, 6);
    let path = prefix;
    for (const b of from) path += letters[b % letters.length];
    try {
      mkdirSync(path);
      return path;
    } catch (e) {
      if (!(e instanceof SystemError) || e.code !== "EEXIST") throw e;
    }
  }
}

// With a callback: the work is done at once, and only the result comes later.
type Failure = Error | null;
type After = (error: Failure) => void;
function later<T>(done: any, work: () => T): void {
  if (typeof done !== "function") throw new __TypeCode("The \"cb\" argument must be of type function. Received " + (done === undefined ? "undefined" : typeof done));
  let error: any = null;
  let got: any = undefined;
  try { got = work(); } catch (e) { error = e; }
  setImmediate(() => { if (error !== null) done(error); else if (got === undefined) done(null); else done(null, got); });
}
export function readFile(path: string | number, done: (error: Failure, data: Buffer) => void): void;
export function readFile(path: string | number, options: null | { encoding?: null; flag?: string }, done: (error: Failure, data: Buffer) => void): void;
export function readFile(path: string | number, options: string | { encoding: string; flag?: string }, done: (error: Failure, data: string) => void): void;
export function readFile(path: any, options: any, done?: any): void {
  if (done === undefined) later(options, () => readFileSync(path));
  else later<string | Buffer>(done, () => (typeof options === "string" ? readFileSync(path, options) : options === null || options === undefined || typeof options.encoding !== "string" ? readFileSync(path) : readFileSync(path, options.encoding as string)));
}
export function writeFile(path: string | number, data: string | Uint8Array, done: After): void;
export function writeFile(path: string | number, data: string | Uint8Array, options: string | Encoding | null, done: After): void;
export function writeFile(path: any, data: any, options: any, done?: any): void { later(done === undefined ? options : done, () => writeFileSync(path, data, done === undefined ? undefined : options)); }
export function appendFile(path: string | number, data: string | Uint8Array, done: After): void;
export function appendFile(path: string | number, data: string | Uint8Array, options: string | Encoding | null, done: After): void;
export function appendFile(path: any, data: any, options: any, done?: any): void { later(done === undefined ? options : done, () => appendFileSync(path, data, done === undefined ? undefined : options)); }
export function mkdir(path: string, done: After): void;
export function mkdir(path: string, options: { recursive?: boolean }, done: After): void;
export function mkdir(path: any, options: any, done?: any): void { later(done === undefined ? options : done, () => mkdirSync(path, done === undefined ? undefined : options)); }
export function rm(path: string, done: After): void;
export function rm(path: string, options: { recursive?: boolean; force?: boolean }, done: After): void;
export function rm(path: any, options: any, done?: any): void { later(done === undefined ? options : done, () => rmSync(path, done === undefined ? undefined : options)); }
export function access(path: string, done: After): void;
export function access(path: string, mode: number, done: After): void;
export function access(path: any, mode: any, done?: any): void { later(done === undefined ? mode : done, () => accessSync(path)); }
// The options can be left out.
function last(options: any, done: any): any { return done === undefined ? options : done; }
function given(options: any, done: any): any { return done === undefined ? undefined : options; }
type Looks = (error: Failure, stats: Stats) => void;
type Names = (error: Failure, files: string[]) => void;
type Text = (error: Failure, path: string) => void;
export function stat(path: string, done: Looks): void;
export function stat(path: string, options: { throwIfNoEntry?: boolean }, done: Looks): void;
export function stat(path: any, options: any, done?: any): void { later(last(options, done), () => done === undefined ? statSync(path) : statSync(path, options)); }
export function lstat(path: string, done: Looks): void;
export function lstat(path: string, options: { throwIfNoEntry?: boolean }, done: Looks): void;
export function lstat(path: any, options: any, done?: any): void { later(last(options, done), () => done === undefined ? lstatSync(path) : lstatSync(path, options)); }
export function readdir(path: string, done: Names): void;
export function readdir(path: string, options: Typed, done: (error: Failure, files: Dirent[]) => void): void;
export function readdir(path: string, options: string | null | Listing, done: Names): void;
export function readdir(path: any, options: any, done?: any): void { later(last(options, done), (): any => listing(path, given(options, done))); }
export function realpath(path: string, done: Text): void;
export function realpath(path: string, options: string | null | { encoding?: string | null }, done: Text): void;
export function realpath(path: any, options: any, done?: any): void { later(last(options, done), () => realpathSync(path)); }
export function readlink(path: string, done: Text): void;
export function readlink(path: string, options: string | null | { encoding?: string | null }, done: Text): void;
export function readlink(path: any, options: any, done?: any): void { later(last(options, done), () => readlinkSync(path)); }
export function mkdtemp(prefix: string, done: Text): void;
export function mkdtemp(prefix: string, options: string | null | { encoding?: string | null }, done: Text): void;
export function mkdtemp(prefix: any, options: any, done?: any): void { later(last(options, done), () => mkdtempSync(prefix)); }
export function unlink(path: string, done: After): void { later(done, () => unlinkSync(path)); }
export function rmdir(path: string, done: After): void;
export function rmdir(path: string, options: {}, done: After): void;
export function rmdir(path: any, options: any, done?: any): void { later(last(options, done), () => rmdirSync(path)); }
export function rename(from: string, to: string, done: After): void { later(done, () => renameSync(from, to)); }
export function copyFile(from: string, to: string, done: After): void;
export function copyFile(from: string, to: string, mode: number, done: After): void;
export function copyFile(from: any, to: any, mode: any, done?: any): void { later(last(mode, done), () => copyFileSync(from, to, given(mode, done))); }
export function exists(path: string, done: (is: boolean) => void): void { const is = existsSync(path); setImmediate(() => done(is)); }

// --- Files by their descriptors.
// Also fd_datasync, fd_sync, fd_filestat_set_size and fd_filestat_set_times.
const CHANGES = 1 + 16 + 64 + 4194304 + 8388608;
const { O_CREAT, O_EXCL, O_TRUNC, O_APPEND } = constants;
function flagsOf(flags: any): number {
  if (typeof flags === "number") return flags;
  switch (flags ?? "r") {
    case "r": case "rs": case "sr": return 0;
    case "r+": case "rs+": case "sr+": return 2;
    case "w": return 1 | O_CREAT | O_TRUNC;
    case "wx": case "xw": return 1 | O_CREAT | O_TRUNC | O_EXCL;
    case "w+": return 2 | O_CREAT | O_TRUNC;
    case "wx+": case "xw+": return 2 | O_CREAT | O_TRUNC | O_EXCL;
    case "a": case "as": case "sa": return 1 | O_CREAT | O_APPEND;
    case "ax": case "xa": return 1 | O_CREAT | O_APPEND | O_EXCL;
    case "a+": case "as+": case "sa+": return 2 | O_CREAT | O_APPEND;
    case "ax+": case "xa+": return 2 | O_CREAT | O_APPEND | O_EXCL;
  }
  throw new __TypeCode("The argument 'flags' is invalid. Received '" + flags + "'", "ERR_INVALID_ARG_VALUE");
}
// WASI does not have modes.
export function openSync(path: string, flags?: string | number | null, mode?: string | number | null): number {
  const f = flagsOf(flags), how = f & 3;
  __enter();
  try {
    return opened(path, ((f & O_CREAT) !== 0 ? 1 : 0) + ((f & O_EXCL) !== 0 ? 4 : 0) + ((f & O_TRUNC) !== 0 ? 8 : 0), how === 0 ? READ : how === 1 ? CHANGES + 4 + 32 + 2097152 : READ + CHANGES, (f & O_APPEND) !== 0);
  } finally {
    __leave();
  }
}
function check(e: number, syscall: string): void { if (e !== 0) throw new SystemError(e, syscall, ""); }
export function closeSync(fd: number): void { check(__wasi_fd_close(fd), "close"); }
type Part = { offset?: number | null; length?: number | null; position?: any };
// How much of `size` bytes `length` from `offset` on is.
function partOf(size: number, offset: number, length: number | null | undefined): number {
  if (offset < 0) throw new __RangeCode("The value of \"offset\" is out of range. It must be >= 0 && <= 9007199254740991. Received " + offset);
  const n = length ?? size - offset;
  if (n < 0 || n > size - offset) throw new __RangeCode("The value of \"length\" is out of range. It must be " + (n < 0 ? ">= 0" : "<= " + (size - offset)) + ". Received " + n);
  return n;
}
function placeOf(position: any): number { return position === null || position === undefined ? -1 : Number(position); }
export function readSync(fd: number, buffer: Uint8Array, options?: Part | null): number;
export function readSync(fd: number, buffer: Uint8Array, offset: number | null | undefined, length?: number | null, position?: any): number;
export function readSync(fd: number, buffer: Uint8Array, offset?: any, length?: any, position?: any): number {
  if (typeof offset === "object" && offset !== null) return readSync(fd, buffer, (offset.offset ?? 0) as number, offset.length, offset.position);
  const from = (offset ?? 0) as number, n = partOf(buffer.length, from, length), at = placeOf(position);
  if (n === 0) return 0;
  __enter();
  try {
    __room(16 + n);
    __store32(BASE, BASE + 16);
    __store32(BASE + 4, n);
    check(at < 0 ? __wasi_fd_read(fd, BASE, 1, BASE + 8) : __wasi_fd_pread(fd, BASE, 1, at, BASE + 8), "read");
    const got = __load32(BASE + 8);
    if (got > 0) buffer.set(__buffer(taken(BASE + 16, got), got), from);
    return got;
  } finally {
    __leave();
  }
}
export function writeSync(fd: number, data: Uint8Array, options?: Part | null): number;
export function writeSync(fd: number, data: Uint8Array, offset: number | null | undefined, length?: number | null, position?: any): number;
export function writeSync(fd: number, text: string, position?: number | null, encoding?: string | null): number;
export function writeSync(fd: number, data: any, offset?: any, length?: any, position?: any): number {
  if (typeof data === "string") return sendAt(fd, Buffer.from(data, length ?? "utf8"), placeOf(offset));
  if (typeof offset === "object" && offset !== null) return writeSync(fd, data as Uint8Array, (offset.offset ?? 0) as number, offset.length, offset.position);
  const all = data as Uint8Array, from = (offset ?? 0) as number, n = partOf(all.length, from, length);
  return sendAt(fd, from === 0 && n === all.length ? all : all.subarray(from, from + n), placeOf(position));
}
function sendAt(fd: number, data: Uint8Array, at: number): number {
  const n = data.length;
  if (at < 0) { writeAll(fd, __raw(data), n, ""); return n; }
  __enter();
  try {
    __room(16 + n);
    put(__raw(data), n, BASE + 16);
    let done = 0;
    while (done < n) {
      __store32(BASE, BASE + 16 + done);
      __store32(BASE + 4, n - done);
      check(__wasi_fd_pwrite(fd, BASE, 1, at + done, BASE + 8), "write");
      done += __load32(BASE + 8);
    }
    return n;
  } finally {
    __leave();
  }
}
export function readvSync(fd: number, buffers: Uint8Array[], position?: number | null): number {
  let n = 0;
  for (const b of buffers) {
    const got = readSync(fd, b, 0, b.length, position === null || position === undefined ? null : position + n);
    n += got;
    if (got < b.length) break;
  }
  return n;
}
export function writevSync(fd: number, buffers: Uint8Array[], position?: number | null): number {
  let n = 0;
  for (const b of buffers) n += sendAt(fd, b, position === null || position === undefined ? -1 : position + n);
  return n;
}
export function fstatSync(fd: number): Stats {
  __enter();
  try {
    __room(64);
    check(__wasi_fd_filestat_get(fd, BASE), "fstat");
    return new Stats();
  } finally {
    __leave();
  }
}
export function fsyncSync(fd: number): void { check(__wasi_fd_sync(fd), "fsync"); }
export function fdatasyncSync(fd: number): void { check(__wasi_fd_datasync(fd), "fdatasync"); }
export function ftruncateSync(fd: number, length?: number | null): void { check(__wasi_fd_filestat_set_size(fd, Math.max(0, length ?? 0)), "ftruncate"); }
export function truncateSync(path: string, length?: number | null): void {
  const fd = openSync(path, "r+");
  try { ftruncateSync(fd, length); } finally { closeSync(fd); }
}
// In nanoseconds.
function timeOf(t: any): number { return t instanceof Date ? t.getTime() * 1000000 : Math.round(Number(t) * 1000) * 1000000; }
type Time = number | string | Date;
export function futimesSync(fd: number, atime: Time, mtime: Time): void { check(__wasi_fd_filestat_set_times(fd, timeOf(atime), timeOf(mtime), 5), "futime"); }
export function utimesSync(path: string, atime: Time, mtime: Time): void { setTimes(path, atime, mtime, 1, "utime"); }
export function lutimesSync(path: string, atime: Time, mtime: Time): void { setTimes(path, atime, mtime, 0, "lutime"); }
function setTimes(path: string, atime: Time, mtime: Time, follow: number, name: string): void {
  __enter();
  try {
    const p = new Place(path, name, PATH);
    const e = __wasi_path_filestat_set_times(p.fd, follow, p.at, p.size, timeOf(atime), timeOf(mtime), 5);
    if (e !== 0) throw new SystemError(e, name, path);
  } finally {
    __leave();
  }
}
export function symlinkSync(target: string, path: string, type?: string | null): void {
  __enter();
  try {
    const p = new Place(path, "symlink", PATH), n = __size8(target), at = p.at + p.size;
    __room(at - BASE + n);
    put(__bytes(target), n, at);
    const e = __wasi_path_symlink(at, n, p.fd, p.at, p.size);
    if (e !== 0) throw new SystemError(e, "symlink", target, path);
  } finally {
    __leave();
  }
}
export function linkSync(from: string, to: string): void {
  __enter();
  try {
    const a = new Place(from, "link", PATH), b = new Place(to, "link", PATH + a.size);
    const e = __wasi_path_link(a.fd, 0, a.at, a.size, b.fd, b.at, b.size);
    if (e !== 0) throw new SystemError(e, "link", from, to);
  } finally {
    __leave();
  }
}

type Opened = (error: Failure, fd: number) => void;
export function open(path: string, done: Opened): void;
export function open(path: string, flags: string | number | null | undefined, done: Opened): void;
export function open(path: string, flags: string | number | null | undefined, mode: string | number | null | undefined, done: Opened): void;
export function open(path: any, flags: any, mode?: any, done?: any): void {
  const f = done ?? mode ?? flags;
  later(f, () => openSync(path, flags === f ? undefined : flags));
}
export function close(fd: number, done?: After): void { later(done ?? ((e: Failure) => { if (e !== null) throw e; }), () => closeSync(fd)); }
export function fstat(fd: number, done: Looks): void;
export function fstat(fd: number, options: {}, done: Looks): void;
export function fstat(fd: any, options: any, done?: any): void { later(last(options, done), () => fstatSync(fd)); }
export function fsync(fd: number, done: After): void { later(done, () => fsyncSync(fd)); }
export function fdatasync(fd: number, done: After): void { later(done, () => fdatasyncSync(fd)); }
export function ftruncate(fd: number, done: After): void;
export function ftruncate(fd: number, length: number | null | undefined, done: After): void;
export function ftruncate(fd: any, length: any, done?: any): void { later(last(length, done), () => ftruncateSync(fd, given(length, done))); }
export function truncate(path: string, done: After): void;
export function truncate(path: string, length: number | null | undefined, done: After): void;
export function truncate(path: any, length: any, done?: any): void { later(last(length, done), () => truncateSync(path, given(length, done))); }
export function futimes(fd: number, atime: Time, mtime: Time, done: After): void { later(done, () => futimesSync(fd, atime, mtime)); }
export function utimes(path: string, atime: Time, mtime: Time, done: After): void { later(done, () => utimesSync(path, atime, mtime)); }
export function lutimes(path: string, atime: Time, mtime: Time, done: After): void { later(done, () => lutimesSync(path, atime, mtime)); }
export function link(from: string, to: string, done: After): void { later(done, () => linkSync(from, to)); }
export function symlink(target: string, path: string, done: After): void;
export function symlink(target: string, path: string, type: string | null | undefined, done: After): void;
export function symlink(target: any, path: any, type: any, done?: any): void { later(last(type, done), () => symlinkSync(target, path)); }
// With how many bytes there were, and where they are.
type Moved = (error: Failure, n: number, data: any) => void;
function moved(done: any, data: any, work: () => number): void {
  if (typeof done !== "function") throw new __TypeCode("The \"cb\" argument must be of type function. Received " + (done === undefined ? "undefined" : typeof done));
  let error: any = null, n = 0;
  try { n = work(); } catch (e) { error = e; }
  setImmediate(() => done(error, n, data));
}
export function read(fd: number, done: Moved): void;
export function read(fd: number, buffer: Uint8Array, done: Moved): void;
export function read(fd: number, buffer: Uint8Array, options: Part | null, done: Moved): void;
export function read(fd: number, options: Part & { buffer?: Uint8Array }, done: Moved): void;
export function read(fd: number, buffer: Uint8Array, offset: number | null | undefined, length: number | null | undefined, position: any, done: Moved): void;
export function read(fd: any, buffer: any, offset?: any, length?: any, position?: any, done?: any): void {
  if (typeof buffer === "function") return read(fd as number, Buffer.alloc(16384), buffer);
  if (!(buffer instanceof Uint8Array)) return read(fd as number, (buffer?.buffer ?? Buffer.alloc(16384)) as Uint8Array, buffer, offset);
  const to = buffer as Uint8Array;
  if (typeof offset === "function") moved(offset, to, () => readSync(fd, to));
  else if (typeof length === "function") moved(length, to, () => readSync(fd, to, (offset?.offset ?? 0) as number, offset?.length, offset?.position));
  else moved(done, to, () => readSync(fd, to, offset as number | null, length, position));
}
export function write(fd: number, data: string | Uint8Array, done: Moved): void;
export function write(fd: number, data: string | Uint8Array, a: any, done: Moved): void;
export function write(fd: number, data: string | Uint8Array, a: any, b: any, done: Moved): void;
export function write(fd: number, data: string | Uint8Array, a: any, b: any, c: any, done: Moved): void;
export function write(fd: any, data: any, a?: any, b?: any, c?: any, d?: any): void {
  const done = d ?? c ?? b ?? a, x = a === done ? undefined : a, y = b === done ? undefined : b, z = c === done ? undefined : c;
  if (typeof data === "string") moved(done, data, () => writeSync(fd, data, x as number | null, y));
  else if (typeof x === "object" && x !== null) moved(done, data, () => writeSync(fd, data as Uint8Array, (x.offset ?? 0) as number, x.length, x.position));
  else moved(done, data, () => writeSync(fd, data as Uint8Array, x as number | null, y, z));
}
export function readv(fd: number, buffers: Uint8Array[], done: Moved): void;
export function readv(fd: number, buffers: Uint8Array[], position: number | null, done: Moved): void;
export function readv(fd: any, buffers: any, position: any, done?: any): void { moved(last(position, done), buffers, () => readvSync(fd, buffers, given(position, done))); }
export function writev(fd: number, buffers: Uint8Array[], done: Moved): void;
export function writev(fd: number, buffers: Uint8Array[], position: number | null, done: Moved): void;
export function writev(fd: any, buffers: any, position: any, done?: any): void { moved(last(position, done), buffers, () => writevSync(fd, buffers, given(position, done))); }
