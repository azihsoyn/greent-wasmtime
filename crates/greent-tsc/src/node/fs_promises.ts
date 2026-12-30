import * as fs from "node:fs";

type Encoding = { encoding?: string | null; flag?: string };

// The files are read and written at once; only the results come later.
export function readFile(path: string): Promise<Buffer>;
export function readFile(path: string, options: string | { encoding: string; flag?: string }): Promise<string>;
export function readFile(path: string, options?: string | { encoding: string; flag?: string }): Promise<string> | Promise<Buffer> {
  return options === undefined ? bytes(path) : text(path, options);
}
async function bytes(path: string): Promise<Buffer> { return fs.readFileSync(path); }
async function text(path: string, options: string | { encoding: string; flag?: string }): Promise<string> { return fs.readFileSync(path, options); }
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
