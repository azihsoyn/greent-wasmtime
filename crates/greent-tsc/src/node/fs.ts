import { Contents, PATH, Place, SystemError, randomInto, strings, textAt, writeAll, writeText } from "greent:sys";

const BASE = 65536;
// WASI's rights: fd_read, fd_seek, fd_tell, fd_readdir, fd_filestat_get; and
// fd_write.
const READ = 2 + 4 + 32 + 16384 + 2097152, WRITE = 64;

import { resolve as absolute } from "path";

type Encoding = { encoding?: string | null; flag?: string };

// For `greent:files`.
export function __openToRead(path: string): number { return open(path, 0, READ, false); }
export function __openToWrite(path: string, flags: string): number { return open(path, flags === "a" ? 1 : flags === "wx" ? 1 + 4 : 1 + 8, WRITE, flags === "a"); }

function open(path: string, flags: number, rights: number, append: boolean): number {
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
export function readFileSync(path: string | number, options: null): Buffer;
export function readFileSync(path: string | number, options: string | { encoding: string; flag?: string }): string;
export function readFileSync(path: string | number, options?: string | Encoding | null): string | Buffer {
  __enter();
  try {
    const text = encoding(options) !== null;
    const fd = typeof path === "number" ? path : path === "/dev/stdin" ? 0 : open(path, 0, READ, false);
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

function write(path: string | number, data: string | Uint8Array, flags: number, append: boolean): void {
  __enter();
  try {
    const fd = typeof path === "number" ? path : open(path, flags, WRITE, append);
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
  if (flag === "a") write(path, data, 1, true);
  else if (flag === "wx") write(path, data, 1 + 4, false);
  else write(path, data, 1 + 8, false);
}
export function appendFileSync(path: string | number, data: string | Uint8Array, options?: string | Encoding | null): void {
  encoding(options);
  write(path, data, 1, true);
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
    if (e !== 0) throw new SystemError(e, "rename", from + "' -> '" + to);
  } finally {
    __leave();
  }
}
export function copyFileSync(from: string, to: string, mode: number = 0): void {
  const data = readFileSync(from);
  if ((mode & 1) !== 0 && existsSync(to)) throw new SystemError(20, "copyfile", from + "' -> '" + to);
  writeFileSync(to, data);
}

class Constants { F_OK: number = 0; R_OK: number = 4; W_OK: number = 2; X_OK: number = 1; COPYFILE_EXCL: number = 1; COPYFILE_FICLONE: number = 2; COPYFILE_FICLONE_FORCE: number = 4; }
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
