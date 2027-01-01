import * as fs from "node:fs";

type Encoding = { encoding?: string | null; flag?: string };

// The files are read and written at once; only the results come later.
export function readFile(path: string): Promise<Buffer>;
export function readFile(path: string, options: null | { encoding?: null; flag?: string }): Promise<Buffer>;
export function readFile(path: string, options: string | { encoding: string; flag?: string }): Promise<string>;
export function readFile(path: string, options?: string | Encoding | null): Promise<string> | Promise<Buffer> {
  const e = options === undefined || options === null ? null : typeof options === "string" ? options : options.encoding ?? null;
  return e === null ? bytes(path) : text(path, e);
}
async function bytes(path: string): Promise<Buffer> { return fs.readFileSync(path); }
async function text(path: string, encoding: string): Promise<string> { return fs.readFileSync(path, encoding); }
export async function writeFile(path: string, data: string | Uint8Array, options?: string | Encoding | null): Promise<void> { fs.writeFileSync(path, data, options); }
export async function appendFile(path: string, data: string | Uint8Array, options?: string | Encoding | null): Promise<void> { fs.appendFileSync(path, data, options); }
type Listing = { withFileTypes?: false; recursive?: boolean; encoding?: string | null };
type Typed = { withFileTypes: true; recursive?: boolean; encoding?: string | null };
export function readdir(path: string): Promise<string[]>;
export function readdir(path: string, options: Typed): Promise<fs.Dirent[]>;
export function readdir(path: string, options: string | null | Listing): Promise<string[]>;
export function readdir(path: string, options?: any): Promise<string[]> | Promise<fs.Dirent[]> {
  return typeof options === "object" && options !== null && options.withFileTypes ? entries(path, !!options.recursive) : names(path, options);
}
async function names(path: string, options: any): Promise<string[]> { return options === undefined ? fs.readdirSync(path) : fs.readdirSync(path, options as string | null | Listing); }
async function entries(path: string, recursive: boolean): Promise<fs.Dirent[]> { return fs.readdirSync(path, { withFileTypes: true, recursive }); }
export async function realpath(path: string, options?: string | null | { encoding?: string | null }): Promise<string> { return fs.realpathSync(path); }
export async function readlink(path: string, options?: string | null | { encoding?: string | null }): Promise<string> { return fs.readlinkSync(path); }
export async function stat(path: string): Promise<fs.Stats> { return fs.statSync(path); }
export async function mkdir(path: string, options?: { recursive?: boolean }): Promise<void> { fs.mkdirSync(path, options); }
export async function rm(path: string, options?: { recursive?: boolean; force?: boolean }): Promise<void> { fs.rmSync(path, options); }
export async function unlink(path: string): Promise<void> { fs.unlinkSync(path); }
export async function rename(from: string, to: string): Promise<void> { fs.renameSync(from, to); }
export async function copyFile(from: string, to: string, mode?: number): Promise<void> { fs.copyFileSync(from, to, mode); }
export async function access(path: string, mode?: number): Promise<void> { fs.accessSync(path, mode); }
export async function mkdtemp(prefix: string): Promise<string> { return fs.mkdtempSync(prefix); }
export async function lstat(path: string): Promise<fs.Stats> { return fs.lstatSync(path); }
export async function rmdir(path: string): Promise<void> { fs.rmdirSync(path); }
export { constants } from "node:fs";
type Time = number | string | Date;
export async function truncate(path: string, length?: number | null): Promise<void> { fs.truncateSync(path, length); }
export async function utimes(path: string, atime: Time, mtime: Time): Promise<void> { fs.utimesSync(path, atime, mtime); }
export async function lutimes(path: string, atime: Time, mtime: Time): Promise<void> { fs.lutimesSync(path, atime, mtime); }
export async function link(from: string, to: string): Promise<void> { fs.linkSync(from, to); }
export async function symlink(target: string, path: string, type?: string | null): Promise<void> { fs.symlinkSync(target, path, type); }

type Part = { offset?: number | null; length?: number | null; position?: any };
export class FileHandle {
  #fd: number;
  constructor(fd: number) { this.#fd = fd; }
  get fd(): number { return this.#fd; }
  async read(buffer?: any, offset?: any, length?: number | null, position?: any): Promise<{ bytesRead: number; buffer: any }> {
    if (buffer instanceof Uint8Array) {
      const n = typeof offset === "object" && offset !== null ? fs.readSync(this.#fd, buffer, offset as Part) : fs.readSync(this.#fd, buffer, offset as number | null, length, position);
      return { bytesRead: n, buffer };
    }
    const to = (buffer?.buffer ?? Buffer.alloc(16384)) as Uint8Array;
    return { bytesRead: fs.readSync(this.#fd, to, (buffer?.offset ?? 0) as number, buffer?.length, buffer?.position), buffer: to };
  }
  async write(data: any, offset?: any, length?: any, position?: any): Promise<{ bytesWritten: number; buffer: any }> {
    if (typeof data === "string") return { bytesWritten: fs.writeSync(this.#fd, data, offset as number | null, length), buffer: data };
    const from = data as Uint8Array;
    const n = typeof offset === "object" && offset !== null ? fs.writeSync(this.#fd, from, offset as Part) : fs.writeSync(this.#fd, from, offset as number | null, length, position);
    return { bytesWritten: n, buffer: data };
  }
  async readv(buffers: Uint8Array[], position?: number | null): Promise<{ bytesRead: number; buffers: Uint8Array[] }> { return { bytesRead: fs.readvSync(this.#fd, buffers, position), buffers }; }
  async writev(buffers: Uint8Array[], position?: number | null): Promise<{ bytesWritten: number; buffers: Uint8Array[] }> { return { bytesWritten: fs.writevSync(this.#fd, buffers, position), buffers }; }
  readFile(): Promise<Buffer>;
  readFile(options: null | { encoding?: null }): Promise<Buffer>;
  readFile(options: string | { encoding: string }): Promise<string>;
  readFile(options?: any): any { return this.#all(typeof options === "string" ? options : options?.encoding ?? null); }
  async #all(encoding: string | null): Promise<any> { return encoding === null ? fs.readFileSync(this.#fd) : fs.readFileSync(this.#fd, encoding); }
  async writeFile(data: string | Uint8Array, options?: string | Encoding | null): Promise<void> { fs.writeFileSync(this.#fd, data, options); }
  async appendFile(data: string | Uint8Array, options?: string | Encoding | null): Promise<void> { fs.writeFileSync(this.#fd, data, options); }
  async stat(): Promise<fs.Stats> { return fs.fstatSync(this.#fd); }
  async sync(): Promise<void> { fs.fsyncSync(this.#fd); }
  async datasync(): Promise<void> { fs.fdatasyncSync(this.#fd); }
  async truncate(length?: number | null): Promise<void> { fs.ftruncateSync(this.#fd, length); }
  async utimes(atime: Time, mtime: Time): Promise<void> { fs.futimesSync(this.#fd, atime, mtime); }
  async close(): Promise<void> {
    const fd = this.#fd;
    this.#fd = -1;
    if (fd >= 0) fs.closeSync(fd);
  }
}
export async function open(path: string, flags?: string | number | null, mode?: string | number | null): Promise<FileHandle> { return new FileHandle(fs.openSync(path, flags, mode)); }
